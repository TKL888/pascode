#!/usr/bin/env python3
"""最小有状态 WebDAV 测试服务器——lavcode-sync 端到端验证的无 Docker 替代。

本机无 Docker（bytemark/webdav 镜像不可用），故用 Python 标准库实现一个
真实 HTTP 服务器（真实 socket、真实 hyper/reqwest 客户端栈），只覆盖
`WebDavBackend` 实际使用的动词面：MKCOL / PUT / GET / HEAD / DELETE +
HTTP Basic Auth。这不是通用 WebDAV 服务器；存储为进程内存（重启即清空），
仅供 e2e 验证使用。

版本标识（供冲突检测，与 lavcode-sync 的 stat/ETag 语义对齐）：
- ETag：内容 SHA-256 的带引号 hex（内容一变即变）；
- Last-Modified：GMT 时间（1 秒粒度，仅作退化标识）。

HTTP/1.1 keep-alive 细节：
- 所有响应都带精确 Content-Length（含 401/204）；
- 认证失败时也先读完请求体再回 401 并声明 Connection: close，
  避免残留请求体污染 keep-alive 连接上的下一个请求。

用法：
  webdav_e2e_server.py --port 18080 --user e2e --pass secret [--base /dav]
启动后向 stdout 打印 "READY <url>"（含 base 路径）供编排脚本核对。
"""

import argparse
import base64
import hashlib
import sys
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

LOCK = threading.Lock()
STORE: dict[str, tuple[bytes, float]] = {}  # 存储键 -> (内容, mtime)
COLLS: set[str] = {""}  # 已存在的集合（目录），"" 为根
USERS: dict[str, str] = {}
BASE = "/dav"


class WebDavHandler(BaseHTTPRequestHandler):
    server_version = "LavcodeE2E/0.1"
    protocol_version = "HTTP/1.1"

    # ---------- 认证 ----------
    def authorized(self) -> bool:
        header = self.headers.get("Authorization", "")
        if not header.startswith("Basic "):
            return False
        try:
            decoded = base64.b64decode(header[6:].strip()).decode("utf-8")
        except Exception:
            return False
        user, _, password = decoded.partition(":")
        return USERS.get(user) == password

    def deny_unauthorized(self) -> None:
        # 先消费请求体（keep-alive 流完整性），再回 401 并关闭连接。
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            length = 0
        if length > 0:
            self.rfile.read(length)
        self.send_response(401)
        self.send_header("WWW-Authenticate", 'Basic realm="lavcode-e2e"')
        self.send_header("Connection", "close")
        self.send_header("Content-Length", "0")
        self.end_headers()
        self.close_connection = True

    # ---------- 工具 ----------
    def object_path(self) -> str:
        """URL 路径 → 存储键（去掉 base 前缀与首尾斜杠）。"""
        path = self.path.split("?", 1)[0].split("#", 1)[0]
        if BASE and path.startswith(BASE):
            path = path[len(BASE):]
        return path.strip("/")

    def read_body(self) -> bytes:
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            length = 0
        return self.rfile.read(length) if length > 0 else b""

    def send_bytes(
        self,
        body: bytes,
        status: int,
        extra: dict[str, str] | None = None,
        head_only: bool = False,
    ) -> None:
        self.send_response(status)
        for key, value in (extra or {}).items():
            self.send_header(key, value)
        self.send_header("Content-Length", str(len(body)))
        self.end_headers()
        if not head_only:
            self.wfile.write(body)

    # ---------- 动词 ----------
    def do_PUT(self) -> None:
        if not self.authorized():
            return self.deny_unauthorized()
        body = self.read_body()
        key = self.object_path()
        if not key:
            return self.send_bytes(b"empty path", 400)
        with LOCK:
            parent = key.rpartition("/")[0]
            if parent:
                # 测试服务器从宽：自动补齐父集合（真实 WebDAV 会回 409）。
                # 否则并行 e2e 测试各自 PUT Lavcode/<file> 时会因集合创建
                # 时序不同而随机失败。
                acc = ""
                for part in [p for p in parent.split("/") if p]:
                    acc = f"{acc}/{part}" if acc else part
                    COLLS.add(acc)
            created = key not in STORE
            STORE[key] = (body, time.time())
        self.send_bytes(b"", 201 if created else 204)

    def do_GET(self) -> None:
        if not self.authorized():
            return self.deny_unauthorized()
        self.respond_object(head_only=False)

    def do_HEAD(self) -> None:
        if not self.authorized():
            return self.deny_unauthorized()
        self.respond_object(head_only=True)

    def respond_object(self, head_only: bool) -> None:
        key = self.object_path()
        with LOCK:
            entry = STORE.get(key)
        if entry is None:
            return self.send_bytes(b"not found", 404, head_only=head_only)
        data, mtime = entry
        etag = '"%s"' % hashlib.sha256(data).hexdigest()[:32]
        last_modified = time.strftime(
            "%a, %d %b %Y %H:%M:%S GMT", time.gmtime(mtime)
        )
        self.send_bytes(
            data,
            200,
            {"ETag": etag, "Last-Modified": last_modified},
            head_only,
        )

    def do_DELETE(self) -> None:
        if not self.authorized():
            return self.deny_unauthorized()
        key = self.object_path()
        with LOCK:
            if key not in STORE:
                return self.send_bytes(b"not found", 404)
            del STORE[key]
        self.send_bytes(b"", 204)

    def do_MKCOL(self) -> None:
        if not self.authorized():
            return self.deny_unauthorized()
        self.read_body()
        key = self.object_path()
        with LOCK:
            if not key or key in STORE:
                # 根 / 已是文件：405。lavcode-sync 将 405/409 视为“初始化目的已达成”。
                return self.send_bytes(b"cannot create", 405)
            if key in COLLS:
                # 集合已存在：405（lavcode-sync 视为成功，与原版 Init 语义一致）。
                return self.send_bytes(b"collection exists", 405)
            # 逐级创建父集合（测试服务器从简：父缺失不报 409）。
            parts = [p for p in key.split("/") if p]
            acc = ""
            for part in parts:
                acc = f"{acc}/{part}" if acc else part
                COLLS.add(acc)
            COLLS.add(key)
        self.send_bytes(b"", 201)


def main() -> None:
    parser = argparse.ArgumentParser(description="lavcode-sync e2e WebDAV test server")
    parser.add_argument("--port", type=int, default=18080, help="监听端口（0=随机）")
    parser.add_argument("--user", default="e2e", help="Basic Auth 用户名")
    parser.add_argument("--pass", dest="password", default="e2e-secret", help="Basic Auth 密码")
    parser.add_argument("--base", default="/dav", help="模拟网盘根路径前缀（如坚果云 /dav）")
    args = parser.parse_args()

    global BASE
    BASE = args.base.rstrip("/")
    USERS[args.user] = args.password

    server = ThreadingHTTPServer(("127.0.0.1", args.port), WebDavHandler)
    port = server.server_address[1]
    print(f"READY http://127.0.0.1:{port}{BASE}", flush=True)
    try:
        server.serve_forever()
    except KeyboardInterrupt:
        pass
    finally:
        server.server_close()


if __name__ == "__main__":
    sys.exit(main())
