#!/usr/bin/env bash
# 构造一个符合 LAVCODE1 备份格式规范的“最小 Lavcode 密码箱”样本。
#
# 背景（为何是构造样本而非真实样本）：
# - 本机无 Windows/UWP 环境，无法运行原版 Lavcode 生成真实备份文件；
# - github.com 当前不可达，无法重新克隆原版源码核对加密常量；
# - 本脚本按 docs/data-model.md §3 记录的规范（源码侦察自提交 a540fa7）
#   1:1 重建 LAVCODE1 字节格式：
#     偏移 0:  "LAVCODE1"（8 字节魔数）
#     偏移 8:  SHA256(UTF8(MD5(密码).hex.upper())) 的大写 hex（64 字节）
#     偏移 72: AES-256-CBC/PKCS7 密文（明文 = 最小 SQLite 五表 .lc 密码箱）
#       key = MD5(密码) 的 32 字符大写 hex 字符串的 ASCII 字节（32 字节）
#       IV  = UTF8("Lavcode,the gift")（16 字节固定 IV）
#
# 工具链（sqlite3 + openssl + coreutils）完全独立于本项目 Rust 代码，
# 保证样本不是“用同一实现自证”。样本内全部为虚构数据，不含任何真实密码。
#
# 用法：scripts/make_lavcode1_sample.sh [输出目录]   （默认 testdata/）
# 样本密码固定为 lavcode-test-2026。
set -euo pipefail

OUT_DIR="${1:-testdata}"
PASSWORD="lavcode-test-2026"
PLAIN="$OUT_DIR/lavcode1_plain_db.lc"
SAMPLE="$OUT_DIR/lavcode1_backup_sample.lc"

mkdir -p "$OUT_DIR"

# ---------- 1. 最小明文 .lc 密码箱 ----------
# 五表 DDL 按 data-model.md §2.2 重建（近似：sqlite-net 生成的确切 DDL
# 无法逐字节复原；本样本用于格式层验证，不是数据库引擎层互通）。
# 时间戳采用 sqlite-net 默认 TEXT 风格 yyyy-MM-dd HH:mm:ss.FFFFFFF。
rm -f "$PLAIN"
sqlite3 "$PLAIN" <<'SQL'
CREATE TABLE [Folder] ([Id] text NOT NULL CONSTRAINT [PK_Folder] PRIMARY KEY, [Name] varchar(100), [Order] integer, [LastEditTime] datetime);
CREATE TABLE [Password] ([Id] text NOT NULL CONSTRAINT [PK_Password] PRIMARY KEY, [FolderId] text, [Title] varchar(100), [Value] varchar(100), [Remark] varchar(500), [Order] integer, [LastEditTime] datetime);
CREATE TABLE [Icon] ([Id] text NOT NULL CONSTRAINT [PK_Icon] PRIMARY KEY, [IconType] integer, [Value] varchar);
CREATE TABLE [KeyValuePair] ([Id] varchar NOT NULL CONSTRAINT [PK_KeyValuePair] PRIMARY KEY, [SourceId] varchar, [Key] varchar(100), [Value] varchar(1000));
CREATE TABLE [DelectedItem] ([Id] text NOT NULL CONSTRAINT [PK_DelectedItem] PRIMARY KEY, [StorageType] integer);
INSERT INTO [Folder] VALUES ('11111111-1111-4111-8111-111111111111', '工作', 0, '2026-12-01 10:20:30.1234567');
INSERT INTO [Password] VALUES ('33333333-3333-4333-8333-333333333333', '11111111-1111-4111-8111-111111111111', '示例条目', 'example-password', '样本数据，非真实密码', 0, '2026-12-01 10:20:30.1234567');
INSERT INTO [Icon] VALUES ('33333333-3333-4333-8333-333333333333', 3, 'M0 0h1v1H0z');
INSERT INTO [KeyValuePair] VALUES ('44444444-4444-4444-8444-444444444444', '33333333-3333-4333-8333-333333333333', '账号', 'user@example.com');
INSERT INTO [DelectedItem] VALUES ('77777777-7777-4777-8777-777777777777', 2);
SQL

# ---------- 2. LAVCODE1 加密（openssl 独立工具链） ----------
# key 材料 = MD5(密码) 大写 hex 字符串的 ASCII 字节（.NET Aes.Key 语义）。
md5_upper=$(printf '%s' "$PASSWORD" | openssl dgst -md5 -hex -r | cut -d' ' -f1 | tr 'a-f' 'A-F')
[ "${#md5_upper}" -eq 32 ] || { echo "MD5 输出异常" >&2; exit 1; }
# 校验头 = SHA256(上述 32 字符串的 UTF8 字节) 大写 hex。
sha_upper=$(printf '%s' "$md5_upper" | openssl dgst -sha256 -hex -r | cut -d' ' -f1 | tr 'a-f' 'A-F')
[ "${#sha_upper}" -eq 64 ] || { echo "SHA256 输出异常" >&2; exit 1; }
# openssl -K 需要 key 字节的 hex 编码；这里 key 字节是 32 字符 ASCII，故再编码一层。
key_hex=$(printf '%s' "$md5_upper" | xxd -p | tr -d '\n')
iv_hex=$(printf '%s' 'Lavcode,the gift' | xxd -p | tr -d '\n')
[ "$iv_hex" = "4c6176636f64652c7468652067696674" ] || { echo "IV 常量不符" >&2; exit 1; }

body=$(mktemp)
check=$(mktemp)
trap 'rm -f "$body" "$check"' EXIT
openssl enc -aes-256-cbc -K "$key_hex" -iv "$iv_hex" -nosalt -in "$PLAIN" -out "$body"

{ printf 'LAVCODE1'; printf '%s' "$sha_upper"; cat "$body"; } > "$SAMPLE"

# ---------- 3. 自检 ----------
# 3a. 头部格式：^LAVCODE1[0-9A-F]{64}$（原版 BaseSyncHelper.DecryptFile 的校验）。
head -c 72 "$SAMPLE" | grep -Eq '^LAVCODE1[0-9A-F]{64}$'
# 3b. 用同参数解密回明文并与原库逐字节比较（openssl 独立回路）。
tail -c +73 "$SAMPLE" | openssl enc -d -aes-256-cbc -K "$key_hex" -iv "$iv_hex" -nosalt -out "$check"
cmp "$PLAIN" "$check"

echo "OK: 明文样本 $PLAIN（$(wc -c < "$PLAIN") 字节，五表 SQLite）"
echo "OK: LAVCODE1 样本 $SAMPLE（$(wc -c < "$SAMPLE") 字节，密码 = $PASSWORD）"
echo "OK: 头部格式与解密回路自检通过"
