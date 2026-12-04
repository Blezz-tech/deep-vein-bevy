"""HTTP integration tests using only the Python standard library."""
from contextlib import closing
import gzip
import http.client
import importlib.util
from pathlib import Path
import tempfile
import threading
import unittest

spec = importlib.util.spec_from_file_location("serve", Path(__file__).parents[1] / "web/serve.py")
serve = importlib.util.module_from_spec(spec)
spec.loader.exec_module(serve)


class WebServerTests(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.tmp = tempfile.TemporaryDirectory()
        cls.root = Path(cls.tmp.name)
        cls.data = bytes(range(256)) * 4
        (cls.root / "engine.bin").write_bytes(cls.data)
        (cls.root / "engine.bin.gz").write_bytes(gzip.compress(cls.data))
        (cls.root / "index.html").write_text("ready")
        (cls.root / "empty.bin").touch()
        (cls.root / "escape").symlink_to(Path(__file__).resolve())
        class Handler(serve.Handler):
            root = cls.root
            def log_message(self, *args):
                pass
        cls.server = serve.Server(("127.0.0.1", 0), Handler)
        cls.thread = threading.Thread(target=cls.server.serve_forever, daemon=True)
        cls.thread.start()

    @classmethod
    def tearDownClass(cls):
        cls.server.shutdown()
        cls.server.server_close()
        cls.thread.join()
        cls.tmp.cleanup()

    def request(self, path="/engine.bin", method="GET", headers=None):
        with closing(http.client.HTTPConnection(*self.server.server_address, timeout=2)) as conn:
            conn.request(method, path, headers=headers or {})
            response = conn.getresponse()
            return response.status, dict(response.getheaders()), response.read()

    def test_full_and_index(self):
        status, headers, data = self.request()
        self.assertEqual((status, data), (200, self.data))
        self.assertEqual(int(headers["Content-Length"]), len(data))
        self.assertEqual(self.request("/?hello=1")[2], b"ready")

    def test_partial(self):
        for value, expected in [("bytes=0-0", self.data[:1]), ("bytes=2-8", self.data[2:9]),
                                ("bytes=-8", self.data[-8:]), ("bytes=1000-", self.data[1000:]),
                                ("bytes=1000-9999", self.data[1000:])]:
            with self.subTest(value=value):
                status, headers, data = self.request(headers={"Range": value, "Accept-Encoding": "gzip"})
                self.assertEqual((status, data), (206, expected))
                self.assertNotIn("Content-Encoding", headers)
                self.assertEqual(int(headers["Content-Length"]), len(data))

    def test_invalid_ranges(self):
        for value in ["bytes=9999-", "bytes=7-2", "bytes=-0", "bytes=-", "bytes=x-y", "bytes=0-1,3-4"]:
            with self.subTest(value=value):
                status, headers, data = self.request(headers={"Range": value})
                self.assertEqual((status, data), (416, b""))
                self.assertEqual(headers["Content-Range"], "bytes */1024")

    def test_gzip(self):
        status, headers, data = self.request(headers={"Accept-Encoding": "gzip"})
        self.assertEqual(status, 200)
        self.assertEqual(headers["Content-Encoding"], "gzip")
        self.assertEqual(gzip.decompress(data), self.data)
        for encoding in ["gzip;q=0", "gzip;q=invalid", "notgzip"]:
            self.assertNotIn("Content-Encoding", self.request(headers={"Accept-Encoding": encoding})[1])

    def test_head(self):
        status, headers, data = self.request(method="HEAD", headers={"Range": "bytes=4-7"})
        self.assertEqual((status, data, headers["Content-Length"]), (206, b"", "4"))

    def test_missing_and_traversal(self):
        for path in ["/missing", "/../Cargo.toml", "/%2e%2e/Cargo.toml", "/escape", "/%00"]:
            with self.subTest(path=path):
                self.assertEqual(self.request(path)[0], 404)

    def test_empty_file(self):
        self.assertEqual(self.request("/empty.bin")[2], b"")
        self.assertEqual(self.request("/empty.bin", headers={"Range": "bytes=0-0"})[0], 416)


if __name__ == "__main__":
    unittest.main()
