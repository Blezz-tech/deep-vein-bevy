"""Exercise shell orchestration with a fake cargo; NOT a Rust/WASM build."""
import base64
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import unittest

ROOT = Path(__file__).parents[1]
SENTINEL = "// previous generated payload\n"


class BuildScriptTests(unittest.TestCase):
    def setUp(self):
        self.tmp = tempfile.TemporaryDirectory()
        self.addCleanup(self.tmp.cleanup)
        self.root = Path(self.tmp.name)
        (self.root / "scripts").mkdir(parents=True)
        shutil.copy2(ROOT / "scripts/build-sim-wasm.sh",
                     self.root / "scripts/build-sim-wasm.sh")
        out = self.root / "web/src/dvl"
        out.mkdir(parents=True)
        (out / "wasmData.ts").write_text(SENTINEL)
        self.bin = self.root / "bin"
        self.bin.mkdir()
        target = self.root / "custom-target"
        self.env = {**os.environ, "PATH": f"{self.bin}:{os.environ['PATH']}",
                    "CARGO_TARGET_DIR": str(target)}
        self.tool("cargo", """#!/usr/bin/env bash
set -eu
[ "${FAIL_CARGO:-0}" = 0 ] || exit 42
out="$CARGO_TARGET_DIR/wasm32-unknown-unknown/release/deep_vein_sim.wasm"
mkdir -p "$(dirname "$out")"
printf 'fake sim module' > "$out"
""")

    def tool(self, name, content):
        path = self.bin / name
        path.write_text(content)
        path.chmod(0o755)

    def run_build(self, **env):
        return subprocess.run(["bash", "scripts/build-sim-wasm.sh"], cwd=self.root,
                              env={**self.env, **env}, capture_output=True, text=True)

    def payload(self):
        return (self.root / "web/src/dvl/wasmData.ts").read_text()

    def test_missing_cargo_preserves_previous_payload(self):
        (self.bin / "cargo").unlink()
        env = {**self.env, "PATH": str(self.bin)}
        bash = shutil.which("bash") or "/bin/bash"
        result = subprocess.run([bash, "scripts/build-sim-wasm.sh"], cwd=self.root,
                                env=env, capture_output=True, text=True)
        self.assertNotEqual(result.returncode, 0)
        self.assertIn("Required tool not found: cargo", result.stderr)
        self.assertEqual(self.payload(), SENTINEL)

    def test_compile_failure_preserves_previous_payload(self):
        self.assertEqual(self.run_build(FAIL_CARGO="1").returncode, 42)
        self.assertEqual(self.payload(), SENTINEL)

    def test_success_publishes_base64_payload_atomically(self):
        result = self.run_build()
        self.assertEqual(result.returncode, 0, result.stdout + result.stderr)
        payload = self.payload()
        self.assertIn("scripts/build-sim-wasm.sh", payload.splitlines()[0])
        encoded = payload.split('"')[1]
        self.assertEqual(base64.b64decode(encoded), b"fake sim module")
        self.assertTrue(payload.endswith('";\n'))
        self.assertFalse(list((self.root / "web/src/dvl").glob(".wasmData-*")))
        self.assertIn("web/src/dvl/wasmData.ts", result.stdout)


if __name__ == "__main__":
    unittest.main()
