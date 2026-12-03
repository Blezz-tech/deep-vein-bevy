#!/usr/bin/env python3
"""Мини-сервер для веб-билда Deep Vein Logistics.

Зачем свой, а не `python3 -m http.server`:
  * сразу отдаёт заранее сжатые `.gz` (wasm: 16.8 МБ -> 4.6 МБ) с
    `Content-Encoding: gzip`, чтобы большой файл проходил через прокси превью;
  * HTTP/1.1 + `Content-Length` + keep-alive — прокси не рвёт соединение;
  * корректные MIME для `.wasm`, `.js`, `.html`;
  * никакого кеша на время разработки (`Cache-Control: no-store`).

Запуск:  python3 serve.py [порт]      (по умолчанию 8080)
"""
import http.server
import os
import socketserver
import sys

ROOT = os.path.dirname(os.path.abspath(__file__))
# Порт: аргумент -> $PORT -> 8080. Адрес: $HOST -> 0.0.0.0 (в systemd-сервисе
# из NixOS-модуля выставляется 127.0.0.1, чтобы сервер не торчал в сеть).
PORT = int(sys.argv[1]) if len(sys.argv) > 1 else int(os.environ.get("PORT", 8080))
HOST = os.environ.get("HOST", "0.0.0.0")

MIME = {
    ".html": "text/html; charset=utf-8",
    ".js": "text/javascript; charset=utf-8",
    ".wasm": "application/wasm",
    # Бинарник движка спецом отдаём как octet-stream: прокси превью надёжнее
    # пропускает такой тип, чем .wasm (на 16 МБ он рвал соединение).
    ".bin": "application/octet-stream",
    ".css": "text/css; charset=utf-8",
    ".json": "application/json",
    ".png": "image/png",
    ".ttf": "font/ttf",
    ".gz": "application/gzip",
}


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    server_version = "DeepVein/1.0"

    def log_message(self, fmt, *args):  # компактный лог
        sys.stderr.write("%s %s\n" % (self.address_string(), fmt % args))

    def do_HEAD(self):
        self._send(head_only=True)

    def do_GET(self):
        self._send(head_only=False)

    def _resolve(self):
        path = self.path.split("?", 1)[0].split("#", 1)[0]
        if path in ("", "/"):
            path = "/index.html"
        rel = os.path.normpath(path.lstrip("/"))
        if rel.startswith(".."):
            return None
        full = os.path.join(ROOT, rel)
        return full if os.path.isfile(full) else None

    def _send(self, head_only: bool):
        full = self._resolve()
        if full is None:
            body = b"not found"
            self.send_response(404)
            self.send_header("Content-Type", "text/plain; charset=utf-8")
            self.send_header("Content-Length", str(len(body)))
            self.end_headers()
            if not head_only:
                self.wfile.write(body)
            return

        ext = os.path.splitext(full)[1].lower()
        ctype = MIME.get(ext, "application/octet-stream")
        gz = full + ".gz"
        accepts_gzip = "gzip" in self.headers.get("Accept-Encoding", "").lower()
        # .wasm/.js отдаём сжатыми, если клиент умеет.
        # ВАЖНО: при наличии Range сжатие отключаем — иначе браузер не может
        # докачивать кусками (у gzip-потока нет соответствия байт -> байты).
        has_range = self.headers.get("Range", "").startswith("bytes=")
        use_gz = (accepts_gzip and not has_range
                  and os.path.isfile(gz) and ext in (".wasm", ".bin", ".js"))

        payload = gz if use_gz else full
        size = os.path.getsize(payload)

        # Поддержка Range: если клиент/прокси рвёт длинную передачу, браузер
        # сможет докачать остаток вместо полного рестарта.
        start, end, partial = 0, size - 1, False
        rng = self.headers.get("Range")
        if rng and rng.startswith("bytes=") and not use_gz:
            spec = rng[6:].split(",")[0].strip()
            a, _, b = spec.partition("-")
            try:
                if a:
                    start = int(a)
                    if b:
                        end = min(int(b), size - 1)
                elif b:
                    start = max(0, size - int(b))
                if start <= end < size:
                    partial = True
            except ValueError:
                start, end, partial = 0, size - 1, False

        self.send_response(206 if partial else 200)
        self.send_header("Content-Type", ctype)
        self.send_header("Accept-Ranges", "bytes")
        self.send_header("Content-Length", str(end - start + 1))
        if partial:
            self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
        if use_gz:
            self.send_header("Content-Encoding", "gzip")
            self.send_header("Vary", "Accept-Encoding")
        self.send_header("Cache-Control", "no-store")
        self.send_header("Access-Control-Allow-Origin", "*")
        self.end_headers()
        if head_only:
            return
        with open(payload, "rb") as fh:
            fh.seek(start)
            left = end - start + 1
            while left > 0:
                chunk = fh.read(min(256 * 1024, left))
                if not chunk:
                    break
                self.wfile.write(chunk)
                left -= len(chunk)


class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


if __name__ == "__main__":
    with Server((HOST, PORT), Handler) as httpd:
        print(f"Deep Vein Logistics: http://{HOST}:{PORT}/  (root: {ROOT})", flush=True)
        httpd.serve_forever()
