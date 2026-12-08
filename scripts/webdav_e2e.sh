#!/usr/bin/env bash
# WebDAV 同步端到端验证编排（任务 2）。
#
# 本机无 Docker（bytemark/webdav 不可用），故用 Python stdlib 的
# scripts/webdav_e2e_server.py 起一个真实 HTTP 服务器（真实 socket、
# 真实 reqwest/hyper 客户端栈、Basic Auth、ETag 版本标识），替代容器方案。
#
# 覆盖：
#   - lavcode-sync/tests/e2e_webdav.rs        字节级：MKCOL/PUT/GET/HEAD/DELETE、
#     1 MiB 往返一致性、真实 ETag 冲突检测、错误密码 401；
#   - lavcode-gui/tests/e2e_vault_webdav.rs   全链路：LAVCODE2 加密 → WebDAV
#     上传/下载 → 解密读回等价 → 编辑再同步 → 冲突护栏。
#
# 用法：bash scripts/webdav_e2e.sh
set -euo pipefail

cd "$(dirname "$0")/.."
ROOT=$(pwd)

# 随机空闲端口（避免与占用冲突）。
PORT=$(python3 -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1]); s.close()')
USER="e2e"
PASS="e2e-secret"
LOG=$(mktemp)

python3 scripts/webdav_e2e_server.py --port "$PORT" --user "$USER" --pass "$PASS" >"$LOG" 2>&1 &
SERVER_PID=$!
cleanup() { kill "$SERVER_PID" 2>/dev/null || true; wait "$SERVER_PID" 2>/dev/null || true; }
trap cleanup EXIT

# 等待就绪（连接探针，最多 10 秒）。
python3 - "$PORT" <<'EOF'
import socket, sys, time
port = int(sys.argv[1])
for _ in range(100):
    try:
        s = socket.create_connection(("127.0.0.1", port), timeout=0.5)
        s.close()
        sys.exit(0)
    except OSError:
        time.sleep(0.1)
sys.exit(f"WebDAV 测试服务器未能在 10 秒内就绪（日志：{open('/tmp/webdav-e2e.log').read() if False else '见编排输出'}）")
EOF

export LAVCODE_E2E_WEBDAV_URL="http://127.0.0.1:$PORT/dav"
export LAVCODE_E2E_WEBDAV_USER="$USER"
export LAVCODE_E2E_WEBDAV_PASS="$PASS"
# 防止环境代理把 127.0.0.1 的 e2e 流量导走（gui 全链路测试用默认 reqwest
# 客户端，依赖 no_proxy 环境变量；sync 测试在 builder 里显式 no_proxy()）。
export no_proxy="127.0.0.1,localhost"
export NO_PROXY="127.0.0.1,localhost"
echo "WebDAV 测试服务器已就绪：$LAVCODE_E2E_WEBDAV_URL（PID $SERVER_PID，日志 $LOG）"

echo "== 1/2 lavcode-sync：字节级 e2e（真实服务器） =="
cargo test -q -p lavcode-sync --test e2e_webdav

echo "== 2/2 lavcode-gui：全链路 e2e（加密 → 同步 → 解密） =="
cargo test -q -p lavcode-gui --test e2e_vault_webdav

echo "PASS: WebDAV 端到端验证完成（服务器日志：$LOG）"
