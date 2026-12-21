import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent
WORKERS = Path(os.environ["LLVM_WRAPPER_WORKERS"]).resolve()
VALID = b"define i32 @answer() {\nentry:\nret i32 42\n}\n"
INVALID = b"define i32 @answer() {\nentry:\nret void\n}\n"
VERIFIER_INVALID = (
    b"define i32 @answer() {\nentry:\n"
    b"  %x = add i32 %missing, 1\n  ret i32 %x\n}\n"
)


class WrapperTests(unittest.TestCase):
    def worker(self, name, source):
        return subprocess.run(
            [str(WORKERS / name)], input=source, capture_output=True, timeout=10
        ).returncode

    def test_independent_and_llvm_agree_on_subset(self):
        for name in ("independent-worker", "rust-worker", "ada-worker", "ocaml-worker"):
            with self.subTest(worker=name):
                self.assertEqual(self.worker(name, VALID), 0)
                self.assertEqual(self.worker(name, INVALID), 1)

    def test_llvm_rejects_semantically_invalid_module(self):
        invalid = (
            b"define i32 @answer(i1 %cond) {\nentry:\n"
            b"  br i1 %cond, label %left, label %right\n"
            b"left:\n  %x = add i32 1, 2\n  br label %right\n"
            b"right:\n  ret i32 %x\n}\n"
        )
        for name in ("rust-worker", "ada-worker", "ocaml-worker"):
            with self.subTest(worker=name):
                self.assertEqual(self.worker(name, invalid), 1)
                self.assertEqual(self.worker(name, VERIFIER_INVALID), 1)

    def test_managed_validator_accepts_and_rejects(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "input.ll"
            for source, expected in ((VALID, 0), (INVALID, 1), (b"x" * (1024 * 1024 + 1), 1)):
                path.write_bytes(source)
                result = subprocess.run(
                    [sys.executable, str(ROOT / "validate.py"), "--workers", str(WORKERS), str(path)],
                    capture_output=True,
                    timeout=30,
                )
                self.assertEqual(result.returncode, expected, result.stderr)

    def test_missing_worker_fails_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "input.ll"
            path.write_bytes(VALID)
            result = subprocess.run(
                [sys.executable, str(ROOT / "validate.py"), "--workers", directory, str(path)],
                capture_output=True,
                timeout=10,
            )
            self.assertNotEqual(result.returncode, 0)

    def test_subset_disagreement_is_rejected(self):
        source = b"define i32 @answer() {\nentry:\nret i32 4294967295\n}\n"
        self.assertEqual(self.worker("rust-worker", source), 0)
        self.assertEqual(self.worker("independent-worker", source), 1)
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "input.ll"
            path.write_bytes(source)
            result = subprocess.run(
                [sys.executable, str(ROOT / "validate.py"), "--workers", str(WORKERS), str(path)],
                capture_output=True,
                timeout=10,
            )
            self.assertNotEqual(result.returncode, 0)

    def test_crashing_llvm_worker_fails_closed(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory)
            (path / "input.ll").write_bytes(VALID)
            for name in ("independent-worker", "ada-worker", "ocaml-worker"):
                (path / name).symlink_to(WORKERS / name)
            broken = path / "rust-worker"
            broken.write_text("#!/bin/sh\nexit 2\n", encoding="utf-8")
            broken.chmod(0o700)
            result = subprocess.run(
                [sys.executable, str(ROOT / "validate.py"), "--workers", directory, str(path / "input.ll")],
                capture_output=True,
                timeout=10,
            )
            self.assertNotEqual(result.returncode, 0)
            self.assertIn(b"rust-worker", result.stderr)


if __name__ == "__main__":
    unittest.main()
