#!/usr/bin/env node
/**
 * LAVCODE2 容器格式的独立验证脚本（不依赖本项目任何 Rust 代码）。
 *
 * 规范来源（crates/core/src/crypto.rs 模块文档，与 docs/data-model.md §3 对照）：
 *   偏移 0:  魔数 "LAVCODE2"（8 字节）
 *   偏移 8:  format_version u32 LE
 *   偏移 12: salt_len u16 LE
 *   偏移 14: salt（salt_len 字节）
 *   其后:    t_cost u32 LE、m_cost u32 LE（KiB）、p_cost u8
 *   其后:    nonce 12 字节（AES-256-GCM）
 *   尾部:    密文（AES-256-GCM，末尾 16 字节认证标签）
 *   魔数到 nonce 的整个头部作为 GCM 的 AAD 参与认证。
 *   KDF = Argon2id（参数取自头部），输出 32 字节密钥。
 *
 * 独立工具链：Argon2id 用 hash-wasm（WASM），AES-256-GCM 用 Node 内置
 * node:crypto——与 Rust 侧的 argon2 / aes-gcm crate 是完全不同的实现，
 * 用于交叉验证序列化/解析没有“自证”成分。
 *
 * 用法：
 *   verify_lavcode2.mjs <file.lc2> <password> [--summary]
 *       解密 + 结构校验；--summary 输出机器可读摘要（不含任何敏感值）。
 *   verify_lavcode2.mjs --compare <v1.lc2> <v2.lc2> <password>
 *       比较两个版本：断言“仅密码变更 + 新增条目 + 墓碑追加”，
 *       其余数据逐字段一致（数据结构无损坏检测）。
 *
 * 约定：任何输出都不包含密码/键值对明文；失败以 FAIL 前缀 + 非零退出码。
 */
import { readFileSync } from "node:fs";
import { createDecipheriv } from "node:crypto";
import { argon2id } from "hash-wasm";

const MAGIC = Buffer.from("LAVCODE2", "ascii");

function fail(msg) {
  console.error(`FAIL: ${msg}`);
  process.exit(1);
}

/* ---------- 头部解析（字段边界与 Rust EncryptedVault::decode 同规范） ---------- */
function parseHeader(bytes) {
  if (bytes.length < 8) fail(`文件过短：不足魔数长度（${bytes.length} 字节）`);
  if (!bytes.subarray(0, 8).equals(MAGIC)) {
    fail(`魔数错误：${bytes.subarray(0, 8).toString("hex")}（期望 LAVCODE2）`);
  }
  let off = 8;
  const readU32 = () => { const v = bytes.readUInt32LE(off); off += 4; return v; };
  const readU16 = () => { const v = bytes.readUInt16LE(off); off += 2; return v; };

  const formatVersion = readU32();
  const saltLen = readU16();
  // 与 Rust 侧一致的防御边界（防恶意文件资源耗尽）。
  if (saltLen < 8 || saltLen > 1024) fail(`盐长度越界：${saltLen}（合法 8..=1024）`);
  const salt = bytes.subarray(off, off + saltLen); off += saltLen;
  const tCost = readU32();
  const mCost = readU32();
  const pCost = bytes[off]; off += 1;
  if (tCost < 1 || tCost > 64) fail(`t_cost 越界：${tCost}`);
  if (mCost < 64 * 1024 || mCost > 4096 * 1024) fail(`m_cost 越界：${mCost} KiB`);
  if (pCost < 1 || pCost > 16) fail(`p_cost 越界：${pCost}`);
  const nonce = bytes.subarray(off, off + 12); off += 12;
  const header = bytes.subarray(0, off);
  const ciphertext = bytes.subarray(off);
  if (formatVersion !== 1) fail(`不支持的格式版本：${formatVersion}（期望 1）`);
  if (ciphertext.length < 16) fail(`密文过短：${ciphertext.length} 字节`);
  return { salt, tCost, mCost, pCost, nonce, header, ciphertext };
}

/* ---------- 解密：Argon2id（hash-wasm）+ AES-256-GCM（node:crypto） ---------- */
async function decrypt(fileBytes, password) {
  const h = parseHeader(fileBytes);
  const key = await argon2id({
    password: Buffer.from(password, "utf8"),
    salt: h.salt,
    parallelism: h.pCost,
    iterations: h.tCost,
    memorySize: h.mCost, // KiB，与 Rust ARGON2_MEMORY_KIB 同单位
    hashLength: 32,
    outputType: "binary",
  });
  const body = h.ciphertext.subarray(0, h.ciphertext.length - 16);
  const tag = h.ciphertext.subarray(h.ciphertext.length - 16);
  const decipher = createDecipheriv("aes-256-gcm", key, h.nonce);
  decipher.setAAD(h.header);
  decipher.setAuthTag(tag);
  try {
    return Buffer.concat([decipher.update(body), decipher.final()]);
  } catch {
    fail("GCM 认证失败：密码错误或头部/密文被篡改（AAD 绑定校验生效）");
  }
}

/* ---------- Vault JSON 结构校验（键名对齐原版 PascalCase 规范） ---------- */
const RFC3339 = /^\d{4}-\d{2}-\d{2}T\d{2}:\d{2}:\d{2}(\.\d+)?(Z|[+-]\d{2}:\d{2})$/i;

function requireKeys(obj, keys, where) {
  if (obj === null || typeof obj !== "object") fail(`${where} 不是对象`);
  for (const k of keys) {
    if (!(k in obj)) fail(`${where} 缺少字段 ${k}`);
  }
}

function validateIcon(icon, where) {
  requireKeys(icon, ["Id", "IconType", "Value"], where);
  if (![1, 2, 3].includes(icon.IconType)) {
    fail(`${where}.IconType 应为整数 1..3，实际 ${JSON.stringify(icon.IconType)}`);
  }
  if (typeof icon.Value !== "string") fail(`${where}.Value 应为字符串`);
}

function validateVault(v) {
  requireKeys(v, ["FormatVersion", "CreatedAt", "ModifiedAt", "Folders", "Passwords", "DeletedItems"], "Vault");
  if (v.FormatVersion !== 1) fail(`FormatVersion 应为 1，实际 ${v.FormatVersion}`);
  for (const k of ["CreatedAt", "ModifiedAt"]) {
    if (typeof v[k] !== "string" || !RFC3339.test(v[k])) fail(`Vault.${k} 不是 RFC3339 时间戳`);
  }
  for (const k of ["Folders", "Passwords", "DeletedItems"]) {
    if (!Array.isArray(v[k])) fail(`Vault.${k} 应为数组`);
  }
  v.Folders.forEach((f, i) => {
    const where = `Folders[${i}]`;
    requireKeys(f, ["Id", "Name", "Order", "LastEditTime", "Icon"], where);
    if ("UpdatedAt" in f) fail(`${where} 使用旧键名 UpdatedAt（规范为 LastEditTime）`);
    if (typeof f.LastEditTime !== "string" || !RFC3339.test(f.LastEditTime)) fail(`${where}.LastEditTime 不是 RFC3339`);
    validateIcon(f.Icon, `${where}.Icon`);
  });
  v.Passwords.forEach((p, i) => {
    const where = `Passwords[${i}]`;
    requireKeys(
      p,
      ["Id", "FolderId", "Title", "Value", "Remark", "Order", "LastEditTime", "Icon", "KeyValuePairs"],
      where,
    );
    if ("UpdatedAt" in p) fail(`${where} 使用旧键名 UpdatedAt（规范为 LastEditTime）`);
    if (typeof p.LastEditTime !== "string" || !RFC3339.test(p.LastEditTime)) fail(`${where}.LastEditTime 不是 RFC3339`);
    validateIcon(p.Icon, `${where}.Icon`);
    if (!Array.isArray(p.KeyValuePairs)) fail(`${where}.KeyValuePairs 应为数组`);
    p.KeyValuePairs.forEach((kvp, j) => {
      const w = `${where}.KeyValuePairs[${j}]`;
      requireKeys(kvp, ["Id", "SourceId", "Key", "Value"], w);
      if ("PasswordId" in kvp) fail(`${w} 使用旧键名 PasswordId（规范为 SourceId）`);
    });
  });
  v.DeletedItems.forEach((d, i) => {
    const where = `DeletedItems[${i}]`;
    requireKeys(d, ["Id", "StorageType"], where);
    if (![1, 2].includes(d.StorageType)) fail(`${where}.StorageType 应为整数 1/2，实际 ${d.StorageType}`);
  });
}

async function loadVault(file, password) {
  const plaintext = await decrypt(readFileSync(file), password);
  let json;
  try {
    json = JSON.parse(plaintext.toString("utf8"));
  } catch (e) {
    fail(`解密后的正文不是合法 JSON：${e.message}`);
  }
  validateVault(json);
  return json;
}

/* ---------- --compare：编辑差异断言（数据结构无损坏检测） ---------- */
function canonical(obj) {
  return JSON.stringify(obj);
}

async function compare(v1File, v2File, password) {
  const a = await loadVault(v1File, password);
  const b = await loadVault(v2File, password);

  if (canonical(a.Folders) !== canonical(b.Folders)) fail("Folders 在编辑期间发生变化（应保持不变）");

  const byIdA = new Map(a.Passwords.map((p) => [p.Id, p]));
  const byIdB = new Map(b.Passwords.map((p) => [p.Id, p]));
  if (b.Passwords.length !== a.Passwords.length + 1) {
    fail(`条目数应为 v1+1，实际 v1=${a.Passwords.length} v2=${b.Passwords.length}`);
  }
  let changed = 0;
  for (const [id, pa] of byIdA) {
    const pb = byIdB.get(id);
    if (!pb) fail(`v1 条目在 v2 中丢失：${id}`);
    if (canonical(pa) !== canonical(pb)) {
      // 唯一允许的差异：Value（密码）字段。
      const restA = { ...pa }; delete restA.Value;
      const restB = { ...pb }; delete restB.Value;
      if (canonical(restA) !== canonical(restB)) fail(`条目 ${id} 存在密码以外的字段变化`);
      changed += 1;
    }
  }
  let added = 0;
  for (const id of byIdB.keys()) if (!byIdA.has(id)) added += 1;
  if (changed !== 1) fail(`预期恰有 1 个条目改密码，实际 ${changed}`);
  if (added !== 1) fail(`预期恰有 1 个新增条目，实际 ${added}`);

  for (const d of a.DeletedItems) {
    if (!b.DeletedItems.some((x) => x.Id === d.Id && x.StorageType === d.StorageType)) {
      fail(`墓碑丢失：${d.Id}`);
    }
  }
  if (b.DeletedItems.length !== a.DeletedItems.length + 1) fail("墓碑数应为 v1+1");

  if (Date.parse(b.ModifiedAt) < Date.parse(a.ModifiedAt)) fail("v2.ModifiedAt 未推进");

  console.log(
    `PASS: compare v1(${a.Passwords.length} 条目/${a.Folders.length} 文件夹) → ` +
    `v2(${b.Passwords.length}/${b.Folders.length})：1 处密码变更、1 个新增条目、` +
    `1 个新增墓碑，其余数据逐字段一致`,
  );
}

/* ---------- CLI ---------- */
const argv = process.argv.slice(2);
if (argv[0] === "--compare") {
  if (argv.length !== 4) fail("用法：verify_lavcode2.mjs --compare <v1> <v2> <password>");
  await compare(argv[1], argv[2], argv[3]);
} else if (argv.length >= 2) {
  const vault = await loadVault(argv[0], argv[1]);
  if (argv.includes("--summary")) {
    console.log(JSON.stringify({
      status: "PASS",
      format_version: vault.FormatVersion,
      folders: vault.Folders.length,
      passwords: vault.Passwords.length,
      deleted_items: vault.DeletedItems.length,
      titles: vault.Passwords.map((p) => p.Title),
      keys_used: [...new Set(vault.Passwords.flatMap((p) => p.KeyValuePairs.map((k) => k.Key)))],
    }));
  } else {
    console.log(
      `PASS: ${argv[0]} 解密成功，结构校验通过` +
      `（${vault.Folders.length} 文件夹 / ${vault.Passwords.length} 条目 / ` +
      `${vault.DeletedItems.length} 墓碑；键名规范 LastEditTime/SourceId 均正确）`,
    );
  }
} else {
  console.error("用法：verify_lavcode2.mjs <file.lc2> <password> [--summary]");
  console.error("      verify_lavcode2.mjs --compare <v1> <v2> <password>");
  process.exit(1);
}
