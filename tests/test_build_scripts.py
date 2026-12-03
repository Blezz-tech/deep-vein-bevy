"""Exercise shell orchestration with fake compilers; NOT a Rust/WASM build."""
import gzip
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).parents[1]


class BuildScriptTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        for name in ["build-wasm.sh", "Cargo.lock", "index.html"]:
            shutil.copy2(ROOT / name, self.root / name)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        (self.root / "web/pkg").mkdir(parents=True)
        (self.root / "web/pkg/old.bin").write_bytes(b"previous build")
        self.env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}",
                    "WASM_OPT": "nonexistent-dvl-wasm-opt", "CARGO_TARGET_DIR": "custom-target"}
        self.tool("cargo", """#!/usr/bin/env bash
set -eu
[ "${FAIL_CARGO:-0}" = 0 ] || exit 42
mkdir -p "$CARGO_TARGET_DIR/wasm32-unknown-unknown/wasm-release"
printf 'fake wasm' > "$CARGO_TARGET_DIR/wasm32-unknown-unknown/wasm-release/deep-vein-logistics.wasm"
""")
        self.tool("wasm-bindgen", """#!/usr/bin/env python3
import os, pathlib, sys
if '--version' in sys.argv:
    print('wasm-bindgen ' + os.environ.get('FAKE_VERSION', '0.2.130'))
    sys.exit(0)
out = pathlib.Path(sys.argv[sys.argv.index('--out-dir') + 1])
assert pathlib.Path(sys.argv[-1]).read_bytes() == b'fake wasm'
out.mkdir(parents=True)
(out / 'deep-vein-logistics_bg.wasm').write_bytes(b'fake compiled module')
(out / 'deep-vein-logistics.js').write_text("fetch('deep-vein-logistics_bg.wasm')")
""")

    def tool(self, name, content):
        path = self.bin / name
        path.write_text(content)
        path.chmod(0o755)

    def run_build(self, **env):
        return subprocess.run(["bash", "build-wasm.sh"], cwd=self.root,
                              env={**self.env, **env}, capture_output=True, text=True)

    def test_cli_mismatch_preserves_previous_build(self):
        result = self.run_build(FAKE_VERSION="0.0.0")
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("cargo install wasm-bindgen-cli", result.stderr)
        self.assertTrue((self.root / "web/pkg/old.bin").is_file())

    def test_compile_failure_preserves_previous_build(self):
        self.assertEqual(self.run_build(FAIL_CARGO="1").returncode, 42)
        self.assertTrue((self.root / "web/pkg/old.bin").is_file())

    def test_success_publishes_expected_layout(self):
        result = self.run_build()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        pkg = self.root / "web/pkg"
        self.assertFalse((pkg / "old.bin").exists())
        self.assertEqual((pkg / "engine.bin").read_bytes(), b"fake compiled module")
        self.assertEqual(gzip.decompress((pkg / "engine.bin.gz").read_bytes()), b"fake compiled module")
        self.assertIn("engine.bin", (pkg / "engine.js").read_text())
        self.assertEqual((self.root / "web/index.html").read_bytes(), (ROOT / "index.html").read_bytes())
        self.assertFalse(list((self.root / "web").glob(".build-*")))

    def test_bindgen_failure_cleans_staging_without_destroying_build(self):
        self.tool("wasm-bindgen", """#!/usr/bin/env bash
if [ "$1" = --version ]; then echo 'wasm-bindgen 0.2.130'; else exit 43; fi
""")
        self.assertEqual(self.run_build().returncode, 43)
        self.assertTrue((self.root / "web/pkg/old.bin").is_file())
        self.assertFalse(list((self.root / "web").glob(".build-*")))


if __name__ == "__main__":
    unittest.main()
