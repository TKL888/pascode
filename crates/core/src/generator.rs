//! 商业级密码生成器与强度评估。
//!
//! - **随机源**：操作系统 CSPRNG——`SysRng`（rand 0.10 将 `OsRng` 更名为
//!   `SysRng`，同一 OS 级加密安全随机源，见 rand 0.10.0 变更日志 #1697）。
//!   **禁止**确定性 PRNG（`StdRng`/`SmallRng` 等）；有编译期断言测试守护。
//! - **覆盖保证**：用户勾选的每个字符集在生成结果中至少出现一次，
//!   避免“勾了符号却刚好没生成符号”的统计学意外。
//! - **强度评估**：zxcvbn（Dropbox 开源算法），score 0-4 映射为五级强度。

use rand::TryRng;
use rand::rngs::SysRng;
use serde::{Deserialize, Serialize};
use zxcvbn::zxcvbn;

use crate::error::{CoreError, Result};

/// 符号集（需求指定）。
pub const SYMBOLS: &str = "!@#$%^&*()_+-=[]{}|;:,.<>?";
const UPPERCASE: &str = "ABCDEFGHIJKLMNOPQRSTUVWXYZ";
const LOWERCASE: &str = "abcdefghijklmnopqrstuvwxyz";
const NUMBERS: &str = "0123456789";

/// 由 zxcvbn 的 `guesses_log10` 换算熵值（bits）：log2(10)（标准库常量）。
const LOG2_10: f64 = std::f64::consts::LOG2_10;

/// 密码生成器配置（字段对应原版四个复选框 + 长度）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct PasswordGeneratorConfig {
    /// 密码长度（默认 16）
    pub length: usize,
    /// 使用大写字母 ABC（默认 true）
    pub use_uppercase: bool,
    /// 使用小写字母 abc（默认 true）
    pub use_lowercase: bool,
    /// 使用数字 123（默认 true）
    pub use_numbers: bool,
    /// 使用符号（默认 true；字符集为 [`SYMBOLS`]）
    pub use_symbols: bool,
}

impl Default for PasswordGeneratorConfig {
    fn default() -> Self {
        Self {
            length: 16,
            use_uppercase: true,
            use_lowercase: true,
            use_numbers: true,
            use_symbols: true,
        }
    }
}

impl PasswordGeneratorConfig {
    /// 当前启用的字符集列表（固定顺序，便于测试）。
    pub fn enabled_charsets(&self) -> Vec<&'static str> {
        let mut v = Vec::new();
        if self.use_uppercase {
            v.push(UPPERCASE);
        }
        if self.use_lowercase {
            v.push(LOWERCASE);
        }
        if self.use_numbers {
            v.push(NUMBERS);
        }
        if self.use_symbols {
            v.push(SYMBOLS);
        }
        v
    }
}

/// 密码强度（zxcvbn score 0-4 映射为五级，供前端展示）。
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PasswordStrength {
    /// 极弱（score 0）
    ExtremelyWeak,
    /// 弱（score 1）
    Weak,
    /// 中等（score 2）
    Moderate,
    /// 强（score 3）
    Strong,
    /// 极强（score 4）
    VeryStrong,
}

impl PasswordStrength {
    /// 由 zxcvbn score（0-4）映射到五级强度（≥4 归入极强）。
    pub fn from_zxcvbn_score(score: u8) -> Self {
        match score {
            0 => Self::ExtremelyWeak,
            1 => Self::Weak,
            2 => Self::Moderate,
            3 => Self::Strong,
            _ => Self::VeryStrong,
        }
    }

    /// 中文展示标签。
    pub fn label(&self) -> &'static str {
        match self {
            Self::ExtremelyWeak => "极弱",
            Self::Weak => "弱",
            Self::Moderate => "中等",
            Self::Strong => "强",
            Self::VeryStrong => "极强",
        }
    }
}

/// 强度评估报告。
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct StrengthReport {
    pub strength: PasswordStrength,
    /// 熵值估算（bits）= guesses_log10 × log2(10)
    pub entropy_bits: f64,
    /// zxcvbn 估计的破解尝试次数（log10）
    pub guesses_log10: f64,
    /// zxcvbn 原始 score（0-4）
    pub score: u8,
}

/// 评估密码强度（zxcvbn；`user_inputs` 传空，后续可接用户信息以降低误判）。
pub fn evaluate_strength(password: &str) -> Result<StrengthReport> {
    let estimate = zxcvbn(password, &[]);
    let score: u8 = estimate.score().into();
    let guesses_log10 = estimate.guesses_log10();
    Ok(StrengthReport {
        strength: PasswordStrength::from_zxcvbn_score(score),
        entropy_bits: guesses_log10 * LOG2_10,
        guesses_log10,
        score,
    })
}

/// 用 OS CSPRNG 在 `[0, n)` 内均匀取一个索引（拒绝采样消除模偏差）。
fn random_index(n: usize) -> Result<usize> {
    if n == 0 {
        return Err(CoreError::InvalidConfig("字符集为空".into()));
    }
    let mut rng = SysRng;
    let n64 = n as u64;
    let limit = u64::MAX / n64 * n64;
    let mut buf = [0u8; 8];
    loop {
        rng.try_fill_bytes(&mut buf)
            .map_err(|e| CoreError::Random(format!("操作系统随机源失败：{e}")))?;
        let x = u64::from_le_bytes(buf);
        if x < limit {
            return Ok((x % n64) as usize);
        }
    }
}

/// 生成一个符合配置的密码。
///
/// 保证：
/// - 长度恰为 `config.length`；
/// - 用户勾选的每个字符集至少出现一次；
/// - 不含未勾选字符集中的任何字符。
///
/// # 错误
/// - [`CoreError::InvalidConfig`]：未勾选任何字符集，
///   或 `length` 小于勾选的字符集数量（无法保证每个集合至少一次）。
/// - [`CoreError::Random`]：操作系统随机源失败。
pub fn generate_password(config: &PasswordGeneratorConfig) -> Result<String> {
    let sets = config.enabled_charsets();
    if sets.is_empty() {
        return Err(CoreError::InvalidConfig("必须至少勾选一个字符集".into()));
    }
    if config.length < sets.len() {
        return Err(CoreError::InvalidConfig(format!(
            "长度（{}）不能小于已勾选的字符集数量（{}），否则无法保证每个字符集至少出现一次",
            config.length,
            sets.len()
        )));
    }

    let set_chars: Vec<Vec<char>> = sets.iter().map(|s| s.chars().collect()).collect();
    let pool: Vec<char> = set_chars.iter().flatten().copied().collect();

    // 先从每个启用字符集各抽 1 个字符（保证覆盖），
    // 再从合并字符池补齐剩余长度。
    let mut chars = Vec::with_capacity(config.length);
    for cs in &set_chars {
        chars.push(cs[random_index(cs.len())?]);
    }
    while chars.len() < config.length {
        chars.push(pool[random_index(pool.len())?]);
    }

    // Fisher–Yates 洗牌（均匀）：避免开头恰好是四个固定字符集的各一个。
    for i in (1..chars.len()).rev() {
        let j = random_index(i + 1)?;
        chars.swap(i, j);
    }

    Ok(chars.into_iter().collect())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn default_config_is_sixteen_with_all_sets() {
        let c = PasswordGeneratorConfig::default();
        assert_eq!(c.length, 16);
        assert!(c.use_uppercase && c.use_lowercase && c.use_numbers && c.use_symbols);
    }

    /// 空配置（未勾选任何字符集）必须返回 InvalidConfig，而不是 panic 或空串。
    #[test]
    fn empty_config_is_error() {
        let config = PasswordGeneratorConfig {
            length: 16,
            use_uppercase: false,
            use_lowercase: false,
            use_numbers: false,
            use_symbols: false,
        };
        assert!(matches!(
            generate_password(&config).unwrap_err(),
            CoreError::InvalidConfig(_)
        ));
    }

    /// 长度小于勾选的字符集数量必须返回 InvalidConfig。
    #[test]
    fn length_below_charset_count_is_error() {
        let config = PasswordGeneratorConfig {
            length: 1,
            use_uppercase: true,
            use_lowercase: true,
            use_numbers: false,
            use_symbols: false,
        };
        assert!(matches!(
            generate_password(&config).unwrap_err(),
            CoreError::InvalidConfig(_)
        ));
    }

    /// 遍历全部 15 种非空字符集组合：长度精确、每集合至少一次、无集合外字符。
    #[test]
    fn length_exact_and_charset_coverage_for_all_combinations() {
        for mask in 1..16u8 {
            let config = PasswordGeneratorConfig {
                length: 8,
                use_uppercase: mask & 1 != 0,
                use_lowercase: mask & 2 != 0,
                use_numbers: mask & 4 != 0,
                use_symbols: mask & 8 != 0,
            };
            let pw = generate_password(&config).expect("生成不应失败");
            assert_eq!(pw.len(), 8, "mask={mask}");

            let got: HashSet<char> = pw.chars().collect();
            let expect_present = |flag: bool, set: &str| {
                if flag {
                    assert!(
                        set.chars().any(|c| got.contains(&c)),
                        "mask={mask}：勾选的字符集 {set} 未出现"
                    );
                }
            };
            let expect_absent = |flag: bool, set: &str| {
                if !flag {
                    assert!(
                        !set.chars().any(|c| got.contains(&c)),
                        "mask={mask}：出现了未勾选字符集中的字符"
                    );
                }
            };
            expect_present(config.use_uppercase, UPPERCASE);
            expect_present(config.use_lowercase, LOWERCASE);
            expect_present(config.use_numbers, NUMBERS);
            expect_present(config.use_symbols, SYMBOLS);
            expect_absent(config.use_uppercase, UPPERCASE);
            expect_absent(config.use_lowercase, LOWERCASE);
            expect_absent(config.use_numbers, NUMBERS);
            expect_absent(config.use_symbols, SYMBOLS);
        }
    }

    /// 默认配置生成的 16 位密码应为高强度（zxcvbn score ≥ 3）。
    ///
    /// 熵值阈值按实测校准：zxcvbn（Rust 移植）对 16 位全字符集随机密码的
    /// 熵值估计约为 49.8–53.2 bits（模型较理想值 pool^length 保守），
    /// 50 次抽样全部 score 4；阈值 45 留约 5 bits 余量防偶发模式命中。
    #[test]
    fn generated_default_password_is_strong() {
        let pw = generate_password(&PasswordGeneratorConfig::default()).expect("生成不应失败");
        assert_eq!(pw.len(), 16);
        let report = evaluate_strength(&pw).expect("评估不应失败");
        assert!(
            report.strength >= PasswordStrength::Strong,
            "strength={:?}, entropy={:.1} bits",
            report.strength,
            report.entropy_bits
        );
        assert!(
            report.entropy_bits > 45.0,
            "entropy={:.1} bits 低于实测下限（约 49.8）",
            report.entropy_bits
        );
    }

    /// 弱密码应得到低强度评分。
    #[test]
    fn weak_password_scores_low() {
        let report = evaluate_strength("abc123").expect("评估不应失败");
        assert!(
            report.strength <= PasswordStrength::Weak,
            "abc123 应至多为弱：{:?} ({:.1} bits)",
            report.strength,
            report.entropy_bits
        );
    }

    #[test]
    fn strength_mapping_covers_all_scores() {
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(0),
            PasswordStrength::ExtremelyWeak
        );
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(1),
            PasswordStrength::Weak
        );
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(2),
            PasswordStrength::Moderate
        );
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(3),
            PasswordStrength::Strong
        );
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(4),
            PasswordStrength::VeryStrong
        );
        assert_eq!(
            PasswordStrength::from_zxcvbn_score(9),
            PasswordStrength::VeryStrong,
            "越界 score 应归入极强而不是 panic"
        );
        assert_eq!(PasswordStrength::ExtremelyWeak.label(), "极弱");
        assert_eq!(PasswordStrength::VeryStrong.label(), "极强");
    }

    #[test]
    fn symbol_set_matches_spec() {
        assert_eq!(SYMBOLS, "!@#$%^&*()_+-=[]{}|;:,.<>?");
        assert_eq!(SYMBOLS.chars().count(), 26);
    }

    /// 编译期断言：随机源必须是 OS 级 CSPRNG。
    /// rand 0.10 的 `SysRng`（原 `OsRng`）是错误类型为 `getrandom::Error` 的可失败 `TryRng`；
    /// 若未来误换成 `StdRng`/`SmallRng` 等确定性 PRNG（Error = Infallible），此测试编译失败。
    #[test]
    fn random_source_is_os_csprng() {
        fn assert_os_rng<R: rand::TryRng<Error = getrandom::Error>>(_: &R) {}
        assert_os_rng(&SysRng);
    }
}
