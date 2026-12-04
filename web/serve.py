#!/usr/bin/env python3
"""Development server for the generated web build (single byte ranges + gzip)."""
import argparse
import http.server
import os
from pathlib import Path
import re
import socketserver
from urllib.parse import unquote, urlsplit

ROOT = Path(__file__).resolve().parent / "dist"
MIME = {".html": "text/html; charset=utf-8", ".js": "text/javascript; charset=utf-8",
        ".wasm": "application/wasm", ".bin": "application/octet-stream",
        ".css": "text/css; charset=utf-8", ".json": "application/json",
        ".png": "image/png", ".ttf": "font/ttf", ".gz": "application/gzip"}


def byte_range(header, size):
    """Return an inclusive single range; reject malformed/unsatisfiable ranges."""
    match = re.fullmatch(r"bytes=(\d*)-(\d*)", header.strip())
    if not match or size == 0:
        raise ValueError("invalid range")
    first, last = match.groups()
    if not first:
        if not last or int(last) <= 0:
            raise ValueError("invalid suffix")
        return max(0, size - int(last)), size - 1
    start = int(first)
    end = min(int(last), size - 1) if last else size - 1
    if start >= size or end < start:
        raise ValueError("unsatisfiable range")
    return start, end


def accepts_gzip(header):
    for item in header.lower().split(","):
        coding, *params = item.strip().split(";")
        if coding == "gzip":
            try:
                quality = next((float(p.strip()[2:]) for p in params if p.strip().startswith("q=")), 1.0)
                return 0 < quality <= 1
            except ValueError:
                return False
    return False


class Handler(http.server.BaseHTTPRequestHandler):
    protocol_version = "HTTP/1.1"
    root = ROOT

    def do_HEAD(self):
        self._send(head_only=True)

    def do_GET(self):
        self._send(head_only=False)

    def _resolve(self):
        path = unquote(urlsplit(self.path).path).lstrip("/") or "index.html"
        try:
            root = Path(self.root).resolve()
            full = (root / path).resolve()
            if not full.is_relative_to(root) or not full.is_file():
                return None
            return full
        except (OSError, ValueError):
            return None

    def _send(self, head_only):
        full = self._resolve()
        if full is None:
            self.send_error(404, "Not found. Build the web version with `npm run build` in web/ first.")
            return
        ext = full.suffix.lower()
        compressed = Path(str(full) + ".gz")
        range_header = self.headers.get("Range")
        use_gz = (not range_header and accepts_gzip(self.headers.get("Accept-Encoding", ""))
                  and compressed.is_file() and ext in (".wasm", ".bin", ".js"))
        payload = compressed if use_gz else full
        try:
            fh = payload.open("rb")
        except OSError:
            self.send_error(404)
            return
        with fh:
            size = os.fstat(fh.fileno()).st_size
            start, end = 0, size - 1
            partial = bool(range_header and range_header.startswith("bytes="))
            if partial:
                try:
                    start, end = byte_range(range_header, size)
                except ValueError:
                    self.send_response(416)
                    self.send_header("Content-Range", f"bytes */{size}")
                    self.send_header("Content-Length", "0")
                    self.end_headers()
                    return
            self.send_response(206 if partial else 200)
            self.send_header("Content-Type", MIME.get(ext, "application/octet-stream"))
            self.send_header("Content-Length", str(end - start + 1))
            self.send_header("Accept-Ranges", "bytes")
            self.send_header("Cache-Control", "no-store")
            self.send_header("Vary", "Accept-Encoding")
            if partial:
                self.send_header("Content-Range", f"bytes {start}-{end}/{size}")
            if use_gz:
                self.send_header("Content-Encoding", "gzip")
            self.end_headers()
            if head_only:
                return
            try:
                fh.seek(start)
                left = end - start + 1
                while left > 0:
                    chunk = fh.read(min(256 * 1024, left))
                    if not chunk:
                        break
                    self.wfile.write(chunk)
                    left -= len(chunk)
            except (BrokenPipeError, ConnectionResetError):
                pass  # Browser canceled a probe or navigated away.


class Server(socketserver.ThreadingTCPServer):
    allow_reuse_address = True
    daemon_threads = True


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("port", nargs="?", type=int, default=os.environ.get("PORT", 4173))
    args = parser.parse_args()
    if not (ROOT / "index.html").is_file():
        parser.error(f"web build not found in {ROOT}; run `npm run build` in web/ first")
    host = os.environ.get("HOST", "0.0.0.0")
    with Server((host, args.port), Handler) as server:
        print(f"Deep Vein Logistics: http://{host}:{args.port}/ (root: {ROOT})", flush=True)
        server.serve_forever()
