#!/usr/bin/env node
/**
 * 用独立工具链（hash-wasm Argon2id + node:crypto AES-256-GCM）按 LAVCODE2
 * 规范创建一个密码箱文件——不经过本项目任何 Rust 代码。
 *
 * 产出作为 golden 样本（testdata/lavcode2_node_sample.lc2），由 Rust 集成
 * 测试 crates/core/tests/golden_formats.rs 读取：证明 Rust 解析器实现的是
 * 规范本身，而不是“只有自己的写入才能读回”的自洽格式。
 *
 * 加密参数与 Rust 默认密码器一致：
 *   Argon2id t_cost=2, m_cost=192*1024 KiB, p_cost=4, salt=16B（随机）
 *   AES-256-GCM nonce=12B（随机），AAD = 魔数到 nonce 的整个头部。
 *
 * 用法：create_lavcode2.mjs <output.lc2> <password>
 */
import { writeFileSync } from "node:fs";
import { createCipheriv, randomBytes } from "node:crypto";
import { argon2id } from "hash-wasm";

const MAGIC = Buffer.from("LAVCODE2", "ascii");
const FORMAT_VERSION = 1;
const SALT_LEN = 16;
const T_COST = 2;
const M_COST_KIB = 192 * 1024;
const P_COST = 4;

/** golden 内容：固定、虚构，Rust 测试按这些值断言。 */
const VAULT = {
  FormatVersion: FORMAT_VERSION,
  CreatedAt: "2026-12-01T10:20:30Z",
  ModifiedAt: "2026-12-02T11:22:33Z",
  Folders: [
    {
      Id: "11111111-1111-4111-8111-111111111111",
      Name: "NodeCreatedFolder",
      Order: 0,
      LastEditTime: "2026-12-01T10:20:30Z",
      Icon: { Id: "", IconType: 3, Value: "M0 0h1v1H0z" },
    },
  ],
  Passwords: [
    {
      Id: "33333333-3333-4333-8333-333333333333",
      FolderId: "11111111-1111-4111-8111-111111111111",
      Title: "NodeMadeItem",
      Value: "node-made-password",
      Remark: "独立脚本生成的 golden 样本，非真实数据",
      Order: 0,
      LastEditTime: "2026-12-01T10:20:30Z",
      Icon: {
        Id: "33333333-3333-4333-8333-333333333333",
        IconType: 3,
        Value: "M0 0h1v1H0z",
      },
      KeyValuePairs: [
        {
          Id: "44444444-4444-4444-8444-444444444444",
          SourceId: "33333333-3333-4333-8333-333333333333",
          Key: "账号",
          Value: "node@example.com",
        },
      ],
    },
  ],
  DeletedItems: [
    { Id: "77777777-7777-4777-8777-777777777777", StorageType: 2 },
  ],
};

const [, , outFile, password] = process.argv;
if (!outFile || !password) {
  console.error("用法：create_lavcode2.mjs <output.lc2> <password>");
  process.exit(1);
}

const salt = randomBytes(SALT_LEN);
const nonce = randomBytes(12);

// 头部：魔数 + version + salt_len + salt + t + m + p + nonce（整体作 AAD）。
const header = Buffer.concat([
  MAGIC,
  Buffer.from([FORMAT_VERSION & 0xff, (FORMAT_VERSION >>> 8) & 0xff, (FORMAT_VERSION >>> 16) & 0xff, (FORMAT_VERSION >>> 24) & 0xff]),
  Buffer.from([salt.length & 0xff, (salt.length >>> 8) & 0xff]),
  salt,
  Buffer.from([T_COST & 0xff, (T_COST >>> 8) & 0xff, (T_COST >>> 16) & 0xff, (T_COST >>> 24) & 0xff]),
  Buffer.from([M_COST_KIB & 0xff, (M_COST_KIB >>> 8) & 0xff, (M_COST_KIB >>> 16) & 0xff, (M_COST_KIB >>> 24) & 0xff]),
  Buffer.from([P_COST]),
  nonce,
]);

const key = await argon2id({
  password: Buffer.from(password, "utf8"),
  salt,
  parallelism: P_COST,
  iterations: T_COST,
  memorySize: M_COST_KIB,
  hashLength: 32,
  outputType: "binary",
});

const plaintext = Buffer.from(JSON.stringify(VAULT), "utf8");
const cipher = createCipheriv("aes-256-gcm", key, nonce);
cipher.setAAD(header);
const body = Buffer.concat([cipher.update(plaintext), cipher.final()]);
// Rust aes-gcm 的输出约定：ciphertext || tag（tag 16 字节在尾部）。
const file = Buffer.concat([header, body, cipher.getAuthTag()]);

writeFileSync(outFile, file);
console.log(`OK: ${outFile}（${file.length} 字节，头部 ${header.length} 字节 + 密文 ${body.length + 16} 字节）`);
console.log("OK: 内容由独立工具链生成（hash-wasm argon2id + node:crypto aes-256-gcm）");
