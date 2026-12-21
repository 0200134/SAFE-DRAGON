#!/usr/bin/env python3
"""Validate LLVM IR and compile the same bytes to a native object."""

import argparse
import os
from pathlib import Path
import resource
import stat
import subprocess
import sys
import tempfile

import sandbox
import validate

MAX_OBJECT = 16 * 1024 * 1024


def limit_compiler():
    resource.setrlimit(resource.RLIMIT_CPU, (10, 10))
    resource.setrlimit(resource.RLIMIT_AS, (1024 * 1024 * 1024,) * 2)
    resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_OBJECT,) * 2)
    resource.setrlimit(resource.RLIMIT_NOFILE, (32, 32))


def build(source, output, workers, compiler):
    if source.resolve() == output.resolve():
        raise ValueError("input and output must be different files")
    data = validate.read_input(source)
    validate.validate_bytes(data, workers)

    compiler = compiler.resolve(strict=True)
    output_parent = output.parent.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix=".safe-dragon-", dir=output_parent) as tmp:
        temporary_object = Path(tmp) / "output.o"
        result = sandbox.run(
            compiler,
            ["-filetype=obj", "-o", "/output/output.o", "-"],
            data,
            timeout=15,
            limits=limit_compiler,
            output_dir=tmp,
        )
        if result.returncode != 0:
            raise ValueError(
                f"LLVM object compilation or sandbox failed ({result.returncode})"
            )
        metadata = temporary_object.lstat()
        if not stat.S_ISREG(metadata.st_mode) or not 0 < metadata.st_size <= MAX_OBJECT:
            raise ValueError("LLVM compiler did not produce an object")
        os.replace(temporary_object, output_parent / output.name)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workers", required=True, type=Path)
    parser.add_argument("--llc", type=Path, default=Path("/usr/bin/llc-18"))
    parser.add_argument("-o", "--output", required=True, type=Path)
    parser.add_argument("input", type=Path)
    args = parser.parse_args()
    try:
        build(args.input, args.output, args.workers, args.llc)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"managed build failed: {error}", file=sys.stderr)
        return 1
    print(f"managed build succeeded: {args.output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
