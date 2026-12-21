#!/usr/bin/env python3
"""Fail-closed LLVM IR subset validation in resource-limited worker processes."""

import argparse
from pathlib import Path
import resource
import subprocess
import sys

import sandbox

MAX_INPUT = 1024 * 1024
MAX_DIAGNOSTICS = 64 * 1024
WORKERS = ("independent-worker", "rust-worker", "ada-worker", "ocaml-worker")


def limit_resources():
    resource.setrlimit(resource.RLIMIT_CPU, (3, 3))
    resource.setrlimit(resource.RLIMIT_AS, (1024 * 1024 * 1024,) * 2)
    resource.setrlimit(resource.RLIMIT_FSIZE, (MAX_DIAGNOSTICS,) * 2)
    resource.setrlimit(resource.RLIMIT_NOFILE, (32, 32))


def read_input(path):
    with path.open("rb") as source:
        data = source.read(MAX_INPUT + 1)
    if len(data) > MAX_INPUT:
        raise ValueError("input exceeds 1 MiB")
    return data


def validate_bytes(data, workers):
    if len(data) > MAX_INPUT:
        raise ValueError("input exceeds 1 MiB")
    for name in WORKERS:
        worker = (workers / name).resolve(strict=True)
        result = sandbox.run(
            worker, [], data, timeout=5, limits=limit_resources
        )
        if result.returncode != 0:
            raise ValueError(
                f"{name} rejected input or sandbox/worker failed ({result.returncode})"
            )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--workers", required=True, type=Path)
    parser.add_argument("input", type=Path)
    args = parser.parse_args()
    try:
        data = read_input(args.input)
        validate_bytes(data, args.workers)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        print(f"validation failed: {error}", file=sys.stderr)
        return 1
    print("validation passed")
    return 0


if __name__ == "__main__":
    sys.exit(main())
