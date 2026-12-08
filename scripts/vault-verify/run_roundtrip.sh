#!/usr/bin/env bash
# LAVCODE2 “编辑 → 保存 → 独立读回”端到端验证编排。
#
# 流程（Rust 侧与 Node 独立侧交叉验证，两侧工具链互不重叠）：
#   1. Rust example：构造密码箱 v1 → 加密落盘 → 解密读回 → 编辑（改密码/
#      增条目/追加墓碑）→ 保存 v2；
#   2. Node 独立脚本（hash-wasm + node:crypto）：解密 v1/v2 并做结构校验
#      （键名规范、枚举整数、RFC3339 时间戳、字段完备性）；
#   3. Node --compare：断言 v1→v2 的差异**恰好**是预期编辑（1 处密码变更、
#      1 个新增条目、1 个新增墓碑），其余数据逐字段一致——即“编辑后保存，
#      数据结构没有损坏”；
#   4. Node 独立创建 LAVCODE2 golden 样本 → cargo golden 测试证明 Rust
#      版能读外部实现产出的文件（双向验证）；
#   5. cargo golden 测试同时确认 Rust 版对 LAVCODE1/明文 SQLite 样本的
#      优雅拒绝。
#
# 用法：scripts/vault-verify/run_roundtrip.sh   （在 workspace 根目录或任意位置）
set -euo pipefail

cd "$(dirname "$0")/../.."
ROOT=$(pwd)
PASSWORD="lavcode-test-2026"
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT

echo "== 1/5 Rust 侧：构造 → 加密 → 解密 → 编辑 → 保存 =="
cargo run -q -p lavcode-core --example vault_edit_roundtrip -- \
  "$WORK/v1.lc2" "$WORK/v2.lc2" "$PASSWORD" | tee "$WORK/edit-summary.json"

echo "== 2/5 Node 独立侧：解密 + 结构校验 v1 =="
node scripts/vault-verify/verify_lavcode2.mjs "$WORK/v1.lc2" "$PASSWORD"

echo "== 3/5 Node 独立侧：解密 + 结构校验 v2，并比较编辑差异 =="
node scripts/vault-verify/verify_lavcode2.mjs "$WORK/v2.lc2" "$PASSWORD"
node scripts/vault-verify/verify_lavcode2.mjs --compare "$WORK/v1.lc2" "$WORK/v2.lc2" "$PASSWORD"

echo "== 4/5 双向验证：Node 独立创建 LAVCODE2 → Rust golden 测试读取 =="
node scripts/vault-verify/create_lavcode2.mjs testdata/lavcode2_node_sample.lc2 "$PASSWORD"
cargo test -q -p lavcode-core --test golden_formats

echo "== 5/5 完成 =="
echo "PASS: LAVCODE2 编辑-保存-独立读回验证完成（样本目录：$ROOT/testdata）"
echo "说明：LAVCODE1 拒绝测试已包含在第 4 步的 golden_formats 测试中。"
