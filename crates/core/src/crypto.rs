//! 密码箱加密层。
//!
//! ## 容器格式（`LAVCODE2`，v1）
//!
//! ```text
//! 偏移  0: 魔数 "LAVCODE2"（8 字节）
//! 偏移  8: format_version u32 LE
//! 偏移 12: salt_len u16 LE
//! 偏移 14: salt（salt_len 字节）
//! 其后:   t_cost u32 LE（Argon2 迭代数）
//! 其后:   m_cost u32 LE（Argon2 内存，KiB）
//! 其后:   p_cost u8（Argon2 并行度）
//! 其后:   nonce 12 字节（AES-GCM）
//! 尾部:   密文（AES-256-GCM，末尾含 16 字节认证标签）
//! ```
//!
//! 魔数到 nonce 的整个头部作为 GCM 的 AAD 参与认证：KDF 参数、盐、nonce
//! 与密文绑定，任何一处的篡改都会导致认证失败。
//!
//! ## 与原版 Windows 格式的兼容性说明
//!
//! 原版**未使用 DPAPI 或任何 Windows 专有加密 API**——其本地库是明文 SQLite，
//! 备份文件是 `LAVCODE1` + 单轮 MD5 派生密钥 + AES-256-CBC（固定 IV、无认证标签），
//! 算法全部来自 .NET `System.Security.Cryptography`（跨平台算法，弱在 KDF 与 IV）。
//!
//! 按产品决策，本实现采用新格式：Argon2id KDF + AES-256-GCM 认证加密。
//! 新格式与旧 `LAVCODE1` 文件**不字节兼容**（见 `docs/architecture-decision.md` §2）。
//! 如需读取旧备份，可后续以 [`VaultCipher`] 的另一个实现（MD5+AES-CBC）接入，
//! 公共 API 不变。
//!
//! ## 随机源
//!
//! 盐与 nonce 每次加密都从操作系统 CSPRNG 新生成。
//! rand 0.10 将 `OsRng` 更名为 `SysRng`（同一 OS 级安全随机源，见 rand 0.10.0 变更日志 #1697）；
//! 0.10 中它是可失败的 `TryRng`（错误类型 `getrandom::Error`），
//! 故通过 `try_fill_bytes` 取随机字节。

use aes_gcm::aead::{Aead, Key, KeyInit, Payload};
use aes_gcm::{Aes256Gcm, Nonce};
use argon2::{Algorithm, Argon2, Params, Version};
use rand::TryRng;
use rand::rngs::SysRng;

use crate::error::{CoreError, Result};
use crate::model::Vault;

/// 文件头魔数。
pub const MAGIC: &[u8; 8] = b"LAVCODE2";

/// 当前格式版本。
pub const FORMAT_VERSION: u32 = 1;

/// 盐长度（字节）。
pub const SALT_LEN: usize = 16;
/// AES-GCM nonce 长度（字节）。
const NONCE_LEN: usize = 12;
/// AES-256 密钥长度（字节）。
const KEY_LEN: usize = 32;

/// 默认 Argon2id 参数：192 MiB / 2 迭代 / 4 并行（OWASP 交互式认证最低推荐值）。
pub const ARGON2_TIME_COST: u32 = 2;
pub const ARGON2_MEMORY_KIB: u32 = 192 * 1024;
pub const ARGON2_PARALLELISM: u8 = 4;

/// 解析旧文件时对 KDF 参数的合理上界（防御恶意文件导致的资源耗尽）。
const MAX_T_COST: u32 = 64;
const MIN_M_COST_KIB: u32 = 64 * 1024;
const MAX_M_COST_KIB: u32 = 4096 * 1024;
const MAX_P_COST: u8 = 16;
/// 盐的合理上界（防御恶意 salt_len）。
const MAX_SALT_LEN: usize = 1024;

/// 加密密码箱：头部（格式版本 + KDF 参数 + 盐 + nonce）+ 密文。
#[derive(Debug, Clone)]
pub struct EncryptedVault {
    pub format_version: u32,
    /// Argon2 盐
    pub salt: Vec<u8>,
    /// Argon2 迭代数
    pub t_cost: u32,
    /// Argon2 内存（KiB）
    pub m_cost: u32,
    /// Argon2 并行度
    pub p_cost: u8,
    /// AES-GCM nonce
    pub nonce: [u8; NONCE_LEN],
    /// 密文（含 GCM 认证标签）
    pub ciphertext: Vec<u8>,
}

impl EncryptedVault {
    /// 头部字节（魔数 → nonce），参与 GCM AAD。
    pub fn header_bytes(&self) -> Vec<u8> {
        let mut out =
            Vec::with_capacity(MAGIC.len() + 4 + 2 + self.salt.len() + 4 + 4 + 1 + NONCE_LEN);
        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&self.format_version.to_le_bytes());
        out.extend_from_slice(&(self.salt.len() as u16).to_le_bytes());
        out.extend_from_slice(&self.salt);
        out.extend_from_slice(&self.t_cost.to_le_bytes());
        out.extend_from_slice(&self.m_cost.to_le_bytes());
        out.push(self.p_cost);
        out.extend_from_slice(&self.nonce);
        out
    }

    /// 序列化为完整文件字节（头部 + 密文）。
    pub fn encode(&self) -> Vec<u8> {
        let mut out = self.header_bytes();
        out.extend_from_slice(&self.ciphertext);
        out
    }

    /// 解析完整文件字节。
    ///
    /// 结构层面的损坏（魔数错误、截断、参数越界）返回
    /// [`CoreError::InvalidMagic`] / [`CoreError::MalformedHeader`]；
    /// 数据内容层面的损坏（密文被篡改）要到解密时以 [`CoreError::AuthFailure`] 暴露。
    pub fn decode(bytes: &[u8]) -> Result<Self> {
        if bytes.len() < MAGIC.len() {
            return Err(CoreError::MalformedHeader(format!(
                "文件过短：不足魔数长度 8 字节（实际 {} 字节）",
                bytes.len()
            )));
        }
        if &bytes[..MAGIC.len()] != MAGIC {
            return Err(CoreError::InvalidMagic(bytes[..MAGIC.len()].to_vec()));
        }

        let mut off = MAGIC.len();
        let version = u32::from_le_bytes(
            take(bytes, &mut off, 4)?
                .try_into()
                .expect("take(4) 已保证长度为 4"),
        );
        if version != FORMAT_VERSION {
            return Err(CoreError::MalformedHeader(format!(
                "不支持的格式版本：{version}（当前仅支持 {FORMAT_VERSION}）"
            )));
        }

        let salt_len = u16::from_le_bytes(
            take(bytes, &mut off, 2)?
                .try_into()
                .expect("take(2) 已保证长度为 2"),
        ) as usize;
        if !(8..=MAX_SALT_LEN).contains(&salt_len) {
            return Err(CoreError::MalformedHeader(format!(
                "盐长度越界：{salt_len}（合法范围 8..={MAX_SALT_LEN}）"
            )));
        }
        let salt = take(bytes, &mut off, salt_len)?.to_vec();

        let t_cost = u32::from_le_bytes(
            take(bytes, &mut off, 4)?
                .try_into()
                .expect("take(4) 已保证长度为 4"),
        );
        let m_cost = u32::from_le_bytes(
            take(bytes, &mut off, 4)?
                .try_into()
                .expect("take(4) 已保证长度为 4"),
        );
        let p_cost = take(bytes, &mut off, 1)?[0];
        if !(1..=MAX_T_COST).contains(&t_cost)
            || !(MIN_M_COST_KIB..=MAX_M_COST_KIB).contains(&m_cost)
            || !(1..=MAX_P_COST).contains(&p_cost)
        {
            return Err(CoreError::MalformedHeader(format!(
                "KDF 参数越界：t={t_cost}, m={m_cost} KiB, p={p_cost}"
            )));
        }

        let nonce: [u8; NONCE_LEN] = take(bytes, &mut off, NONCE_LEN)?
            .try_into()
            .expect("take(NONCE_LEN) 已保证长度为 12");

        let ciphertext = bytes[off..].to_vec();
        if ciphertext.len() < 16 {
            return Err(CoreError::MalformedHeader(format!(
                "密文过短：{0} 字节（至少需 16 字节认证标签）",
                ciphertext.len()
            )));
        }

        Ok(Self {
            format_version: version,
            salt,
            t_cost,
            m_cost,
            p_cost,
            nonce,
            ciphertext,
        })
    }
}

/// 从 `bytes` 偏移 `off` 处读取 `n` 字节并推进 `off`。
fn take<'a>(bytes: &'a [u8], off: &mut usize, n: usize) -> Result<&'a [u8]> {
    if bytes.len() < *off + n {
        return Err(CoreError::MalformedHeader(format!(
            "文件截断：头部至少需要 {} 字节（实际 {} 字节）",
            *off + n,
            bytes.len()
        )));
    }
    let s = &bytes[*off..*off + n];
    *off += n;
    Ok(s)
}

/// 密码箱密码器抽象（可替换）。
///
/// 当前默认实现为 [`Argon2AesGcmCipher`]。若未来需要读写旧 `LAVCODE1`
/// 格式（MD5 派生密钥 + AES-256-CBC），可作为另一个实现注入
/// [`encrypt_vault_with`] / [`decrypt_vault_with`]，公共 API 保持不变。
pub trait VaultCipher {
    /// 密码器标识（诊断用）。
    fn name(&self) -> &'static str;

    /// 用主密码加密明文（密码箱 JSON 文档），产出完整加密容器。
    fn encrypt(&self, plaintext: &[u8], password: &str) -> Result<EncryptedVault>;

    /// 用主密码解密。主密码错误或数据被篡改时返回 [`CoreError::AuthFailure`]。
    fn decrypt(&self, bundle: &EncryptedVault, password: &str) -> Result<Vec<u8>>;
}

/// 默认密码器：Argon2id（OWASP 推荐参数）+ AES-256-GCM 认证加密。
#[derive(Debug, Clone, Copy, Default)]
pub struct Argon2AesGcmCipher;

impl VaultCipher for Argon2AesGcmCipher {
    fn name(&self) -> &'static str {
        "argon2id-aes256-gcm"
    }

    fn encrypt(&self, plaintext: &[u8], password: &str) -> Result<EncryptedVault> {
        // 每次加密都重新随机生成盐与 nonce（OS CSPRNG：rand 0.10 的 SysRng，即原 OsRng）。
        // 禁止使用确定性 PRNG（StdRng/SmallRng 等）。
        let mut rng = SysRng;
        let mut salt = [0u8; SALT_LEN];
        rng.try_fill_bytes(&mut salt)
            .map_err(|e| CoreError::Random(format!("操作系统随机源失败：{e}")))?;
        let mut nonce = [0u8; NONCE_LEN];
        rng.try_fill_bytes(&mut nonce)
            .map_err(|e| CoreError::Random(format!("操作系统随机源失败：{e}")))?;

        let key = derive_key(
            password,
            &salt,
            ARGON2_TIME_COST,
            ARGON2_MEMORY_KIB,
            ARGON2_PARALLELISM,
        )?;
        let cipher = aes256gcm_from_key(&key)?;
        let gcm_nonce = Nonce::try_from(nonce.as_slice())
            .map_err(|e| CoreError::Encryption(format!("nonce 长度错误：{e}")))?;

        let bundle = EncryptedVault {
            format_version: FORMAT_VERSION,
            salt: salt.to_vec(),
            t_cost: ARGON2_TIME_COST,
            m_cost: ARGON2_MEMORY_KIB,
            p_cost: ARGON2_PARALLELISM,
            nonce,
            ciphertext: Vec::new(),
        };
        let aad = bundle.header_bytes();
        let ciphertext = cipher
            .encrypt(
                &gcm_nonce,
                Payload {
                    msg: plaintext,
                    aad: &aad,
                },
            )
            .map_err(|e| CoreError::Encryption(format!("AES-GCM 加密失败：{e}")))?;

        Ok(EncryptedVault {
            ciphertext,
            ..bundle
        })
    }

    fn decrypt(&self, bundle: &EncryptedVault, password: &str) -> Result<Vec<u8>> {
        let key = derive_key(
            password,
            &bundle.salt,
            bundle.t_cost,
            bundle.m_cost,
            bundle.p_cost,
        )?;
        let cipher = aes256gcm_from_key(&key)?;
        let gcm_nonce = Nonce::try_from(bundle.nonce.as_slice())
            .map_err(|e| CoreError::Encryption(format!("nonce 长度错误：{e}")))?;
        let aad = bundle.header_bytes();
        cipher
            .decrypt(
                &gcm_nonce,
                Payload {
                    msg: &bundle.ciphertext,
                    aad: &aad,
                },
            )
            // AEAD 无法区分“密码错误”与“密文/头部被篡改”，统一为认证失败。
            .map_err(|_| CoreError::AuthFailure)
    }
}

/// 由 32 字节密钥构造 AES-256-GCM。
fn aes256gcm_from_key(key: &[u8; KEY_LEN]) -> Result<Aes256Gcm> {
    let key = Key::<Aes256Gcm>::try_from(key.as_slice())
        .map_err(|e| CoreError::Encryption(format!("密钥长度错误：{e}")))?;
    Ok(Aes256Gcm::new(&key))
}

/// Argon2id 密钥派生（输出 32 字节 AES-256 密钥）。
fn derive_key(
    password: &str,
    salt: &[u8],
    t_cost: u32,
    m_cost: u32,
    p_cost: u8,
) -> Result<[u8; KEY_LEN]> {
    // argon2 0.6：Params::new(m_cost, t_cost, p_cost, output_len)
    let params = Params::new(m_cost, t_cost, u32::from(p_cost), Some(KEY_LEN))
        .map_err(|e| CoreError::Kdf(format!("Argon2 参数非法：{e}")))?;
    let kdf = Argon2::new(Algorithm::Argon2id, Version::V0x13, params);
    let mut key = [0u8; KEY_LEN];
    kdf.hash_password_into(password.as_bytes(), salt, &mut key)
        .map_err(|e| CoreError::Kdf(e.to_string()))?;
    Ok(key)
}

/// 用默认密码器（Argon2id + AES-256-GCM）加密密码箱，返回完整文件字节。
pub fn encrypt_vault(vault: &Vault, password: &str) -> Result<Vec<u8>> {
    encrypt_vault_with(&Argon2AesGcmCipher, vault, password)
}

/// 用默认密码器解密完整文件字节，返回密码箱。
///
/// # 错误
/// - 文件结构损坏 → [`CoreError::InvalidMagic`] / [`CoreError::MalformedHeader`]
/// - 主密码错误或密文被篡改 → [`CoreError::AuthFailure`]
/// - 正文 JSON 损坏 → [`CoreError::VaultParse`]
pub fn decrypt_vault(bytes: &[u8], password: &str) -> Result<Vault> {
    decrypt_vault_with(&Argon2AesGcmCipher, bytes, password)
}

/// 用指定密码器加密密码箱（供接入旧格式等扩展实现）。
pub fn encrypt_vault_with(
    cipher: &dyn VaultCipher,
    vault: &Vault,
    password: &str,
) -> Result<Vec<u8>> {
    let json = vault.to_json()?;
    let bundle = cipher.encrypt(&json, password)?;
    Ok(bundle.encode())
}

/// 用指定密码器解密文件字节（供接入旧格式等扩展实现）。
pub fn decrypt_vault_with(cipher: &dyn VaultCipher, bytes: &[u8], password: &str) -> Result<Vault> {
    let bundle = EncryptedVault::decode(bytes)?;
    let json = cipher.decrypt(&bundle, password)?;
    Vault::from_json(&json)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::sample_vault;

    #[test]
    fn empty_vault_encrypted_roundtrip() {
        let v = Vault::new();
        let bytes = encrypt_vault(&v, "test-password-123").expect("加密不应失败");
        assert_eq!(&bytes[..8], MAGIC, "文件必须以魔数开头");
        let back = decrypt_vault(&bytes, "test-password-123").expect("解密不应失败");
        assert_eq!(v, back);
    }

    #[test]
    fn complex_vault_encrypted_roundtrip() {
        let v = sample_vault();
        let bytes = encrypt_vault(&v, "p@ssw0rd!").expect("加密不应失败");
        let back = decrypt_vault(&bytes, "p@ssw0rd!").expect("解密不应失败");
        assert_eq!(v, back);
        // 明文密码不得出现在文件字节中
        assert!(
            !bytes.windows(7).any(|w| w == b"s3cret!"),
            "密码明文出现在了密文文件中"
        );
    }

    /// 同一密码箱两次加密必须产生不同字节（盐/nonce 每次随机）。
    #[test]
    fn fresh_salt_and_nonce_per_encryption() {
        let v = Vault::new();
        let a = encrypt_vault(&v, "same-password").expect("加密不应失败");
        let b = encrypt_vault(&v, "same-password").expect("加密不应失败");
        assert_ne!(a, b, "盐/nonce 应为每次加密随机生成");
        // 但两者都能解密
        assert_eq!(decrypt_vault(&a, "same-password").expect("解密不应失败"), v);
        assert_eq!(decrypt_vault(&b, "same-password").expect("解密不应失败"), v);
    }

    /// 错误主密码必须返回明确的 AuthFailure，而不是 panic 或含糊错误。
    #[test]
    fn wrong_password_returns_auth_failure() {
        let v = Vault::new();
        let bytes = encrypt_vault(&v, "correct-password").expect("加密不应失败");
        let err = decrypt_vault(&bytes, "wrong-password").expect_err("错误密码必须失败");
        assert!(
            matches!(err, CoreError::AuthFailure),
            "期望 AuthFailure，实际：{err}"
        );
    }

    /// 魔数错误必须返回 InvalidMagic 解析错误，而不是 panic。
    #[test]
    fn bad_magic_is_parse_error_not_panic() {
        let mut bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        bytes[0] = b'X';
        let err = decrypt_vault(&bytes, "x").expect_err("魔数错误必须失败");
        assert!(matches!(err, CoreError::InvalidMagic(_)));
    }

    /// 头部各截断位置必须返回结构错误，而不是 panic。
    #[test]
    fn truncated_header_is_parse_error_not_panic() {
        let bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        // 头部总长 = 8(魔数)+4(版本)+2(salt_len)+16(salt)+4(t)+4(m)+1(p)+12(nonce) = 51
        for cut in [1usize, 5, 8, 9, 13, 15, 30, 39, 50, 51] {
            let err =
                decrypt_vault(&bytes[..cut], "x").expect_err(&format!("截断到 {cut} 字节必须失败"));
            assert!(
                matches!(
                    err,
                    CoreError::InvalidMagic(_) | CoreError::MalformedHeader(_)
                ),
                "截断到 {cut} 字节应为结构错误，实际：{err}"
            );
        }
    }

    /// 密文区域截断 → 认证失败（结构完整但 GCM 校验不过），而不是 panic。
    #[test]
    fn truncated_ciphertext_is_auth_failure_not_panic() {
        let bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        for cut in [bytes.len() - 2, bytes.len() - 1] {
            let err =
                decrypt_vault(&bytes[..cut], "x").expect_err(&format!("截断到 {cut} 字节必须失败"));
            assert!(
                matches!(err, CoreError::AuthFailure),
                "截断到 {cut} 字节应为认证失败，实际：{err}"
            );
        }
    }

    /// 密文被篡改必须返回 AuthFailure，而不是 panic。
    #[test]
    fn tampered_ciphertext_returns_auth_failure_not_panic() {
        let mut bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        let last = bytes.len() - 1;
        bytes[last] ^= 0xFF;
        let err = decrypt_vault(&bytes, "x").expect_err("篡改密文必须失败");
        assert!(matches!(err, CoreError::AuthFailure), "实际：{err}");
    }

    /// 头部（AAD）被篡改必须返回 AuthFailure，而不是 panic。
    #[test]
    fn tampered_header_returns_auth_failure_not_panic() {
        let mut bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        // 偏移 20 位于盐（14..30）内：盐是 AAD，篡改后认证必须失败
        bytes[20] ^= 0x01;
        let err = decrypt_vault(&bytes, "x").expect_err("篡改头部必须失败");
        assert!(matches!(err, CoreError::AuthFailure), "实际：{err}");
    }

    /// 恶意 KDF 参数（超大内存）必须被拒绝，而不是挂起。
    #[test]
    fn out_of_range_kdf_params_are_rejected() {
        let bytes = encrypt_vault(&Vault::new(), "x").expect("加密不应失败");
        let mut bad = bytes.clone();
        // 偏移 34..38 = m_cost
        bad[34..38].copy_from_slice(&u32::MAX.to_le_bytes());
        let err = decrypt_vault(&bad, "x").expect_err("参数越界必须失败");
        assert!(matches!(err, CoreError::MalformedHeader(_)), "实际：{err}");
    }

    #[test]
    fn default_cipher_name() {
        assert_eq!(Argon2AesGcmCipher.name(), "argon2id-aes256-gcm");
    }
}
