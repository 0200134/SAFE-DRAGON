import os
from pathlib import Path
import subprocess
import sys
import tempfile
import unittest
from unittest import mock

import managed_build
import sandbox
import validate

ROOT = Path(__file__).resolve().parent
WORKERS = Path(os.environ["LLVM_WRAPPER_WORKERS"]).resolve()
LLC = Path(os.environ.get("LLVM_WRAPPER_LLC", "/usr/bin/llc-18")).resolve()
VALID = b"define i32 @answer() {\nentry:\nret i32 42\n}\n"
INVALID = b"define i32 @answer() {\nentry:\nret void\n}\n"


class ManagedBuildTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.source = self.directory / "input.ll"
        self.output = self.directory / "output.o"
        self.source.write_bytes(VALID)

    def cli(self, workers=WORKERS, compiler=LLC):
        return subprocess.run(
            [
                sys.executable, str(ROOT / "managed_build.py"),
                "--workers", str(workers), "--llc", str(compiler),
                "-o", str(self.output), str(self.source),
            ],
            capture_output=True,
            timeout=30,
        )

    def test_valid_module_produces_linkable_object(self):
        result = self.cli()
        self.assertEqual(result.returncode, 0, result.stderr)
        harness = self.directory / "harness.c"
        harness.write_text(
            "extern int answer(void); int main(void) { return answer() != 42; }\n",
            encoding="utf-8",
        )
        program = self.directory / "program"
        subprocess.run(["cc", str(harness), str(self.output), "-o", str(program)], check=True)
        subprocess.run([str(program)], check=True)

    def test_managed_output_matches_direct_llvm_execution(self):
        direct_output = self.directory / "direct.o"
        subprocess.run(
            [str(LLC), "-filetype=obj", "-o", str(direct_output), str(self.source)],
            check=True,
            timeout=30,
        )
        self.assertEqual(self.cli().returncode, 0)

        harness = self.directory / "harness.c"
        harness.write_text(
            "extern int answer(void); int main(void) { return answer(); }\n",
            encoding="utf-8",
        )
        managed_program = self.directory / "managed-program"
        direct_program = self.directory / "direct-program"
        subprocess.run(
            ["cc", str(harness), str(self.output), "-o", str(managed_program)],
            check=True,
        )
        subprocess.run(
            ["cc", str(harness), str(direct_output), "-o", str(direct_program)],
            check=True,
        )
        managed = subprocess.run([str(managed_program)], check=False)
        direct = subprocess.run([str(direct_program)], check=False)
        self.assertEqual(managed.returncode, direct.returncode)

    def test_invalid_module_and_missing_worker_do_not_publish(self):
        self.source.write_bytes(INVALID)
        self.assertNotEqual(self.cli().returncode, 0)
        self.assertFalse(self.output.exists())
        self.source.write_bytes(VALID)
        self.output.write_bytes(b"existing")
        self.assertNotEqual(self.cli(workers=self.directory).returncode, 0)
        self.assertEqual(self.output.read_bytes(), b"existing")

    def test_compiler_failure_preserves_existing_output(self):
        self.output.write_bytes(b"existing")
        result = self.cli(compiler=Path("/bin/false"))
        self.assertNotEqual(result.returncode, 0)
        self.assertIn(b"compilation or sandbox failed", result.stderr)
        self.assertEqual(self.output.read_bytes(), b"existing")
        self.assertEqual(list(self.directory.glob(".safe-dragon-*")), [])

    def test_compiles_validated_snapshot_even_if_input_changes(self):
        original_validate = validate.validate_bytes

        def mutate_after_validation(data, workers):
            original_validate(data, workers)
            self.source.write_bytes(INVALID)

        with mock.patch.object(validate, "validate_bytes", side_effect=mutate_after_validation):
            managed_build.build(self.source, self.output, WORKERS, LLC)
        self.assertTrue(self.output.is_file())
        harness = self.directory / "harness.c"
        harness.write_text(
            "extern int answer(void); int main(void) { return answer() != 42; }\n",
            encoding="utf-8",
        )
        program = self.directory / "program"
        subprocess.run(["cc", str(harness), str(self.output), "-o", str(program)], check=True)
        subprocess.run([str(program)], check=True)

    def test_rejects_input_as_output_and_oversized_input(self):
        with self.assertRaisesRegex(ValueError, "different files"):
            managed_build.build(self.source, self.source, WORKERS, LLC)
        self.source.write_bytes(b"x" * (validate.MAX_INPUT + 1))
        self.assertNotEqual(self.cli().returncode, 0)
        self.assertFalse(self.output.exists())

    def test_sandbox_failure_does_not_fall_back_to_unsandboxed_execution(self):
        self.output.write_bytes(b"existing")
        with mock.patch.object(sandbox, "BWRAP", Path("/usr/bin/false")):
            with self.assertRaisesRegex(ValueError, "sandbox/worker failed"):
                managed_build.build(self.source, self.output, WORKERS, LLC)
        self.assertEqual(self.output.read_bytes(), b"existing")

    def test_compiler_sandbox_failure_preserves_existing_output(self):
        self.output.write_bytes(b"existing")
        real_run = sandbox.run

        def fail_compiler_sandbox(executable, arguments, data, **kwargs):
            if kwargs.get("output_dir") is not None:
                with mock.patch.object(sandbox, "BWRAP", Path("/usr/bin/false")):
                    return real_run(executable, arguments, data, **kwargs)
            return real_run(executable, arguments, data, **kwargs)

        with mock.patch.object(sandbox, "run", side_effect=fail_compiler_sandbox):
            with self.assertRaisesRegex(ValueError, "compilation or sandbox failed"):
                managed_build.build(self.source, self.output, WORKERS, LLC)
        self.assertEqual(self.output.read_bytes(), b"existing")

    def test_compiler_success_without_output_is_rejected(self):
        self.output.write_bytes(b"existing")
        self.assertNotEqual(self.cli(compiler=Path("/usr/bin/true")).returncode, 0)
        self.assertEqual(self.output.read_bytes(), b"existing")

    def test_compiler_cannot_publish_symlink(self):
        fake_compiler = self.directory / "fake-compiler.c"
        executable = self.directory / "fake-compiler"
        fake_compiler.write_text(
            '#include <unistd.h>\nint main(void) '
            '{ return symlink("/etc/ld.so.cache", "/output/output.o"); }\n',
            encoding="utf-8",
        )
        subprocess.run(["cc", str(fake_compiler), "-o", str(executable)], check=True)
        self.output.write_bytes(b"existing")
        self.assertNotEqual(self.cli(compiler=executable).returncode, 0)
        self.assertEqual(self.output.read_bytes(), b"existing")


if __name__ == "__main__":
    unittest.main()
