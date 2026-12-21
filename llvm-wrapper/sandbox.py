"""Run trusted LLVM tools in a restricted Linux bubblewrap sandbox."""

import os
from pathlib import Path
import subprocess

BWRAP = Path("/usr/bin/bwrap")


def run(executable, arguments, data, *, timeout, limits, output_dir=None):
    executable = Path(executable).resolve(strict=True)
    command = [
        str(BWRAP),
        "--unshare-all",
        "--unshare-user",
        "--disable-userns",
        "--assert-userns-disabled",
        "--die-with-parent",
        "--new-session",
        "--cap-drop",
        "ALL",
        "--dir",
        "/usr",
        "--ro-bind",
        "/usr/lib",
        "/usr/lib",
        "--ro-bind",
        "/usr/lib64",
        "/usr/lib64",
        "--symlink",
        "usr/lib",
        "/lib",
        "--symlink",
        "usr/lib64",
        "/lib64",
        "--dir",
        "/etc",
        "--ro-bind",
        "/etc/ld.so.cache",
        "/etc/ld.so.cache",
        "--ro-bind",
        str(executable),
        "/worker",
        "--dev",
        "/dev",
        "--chdir",
        "/",
        "--clearenv",
    ]
    if output_dir is not None:
        command.extend(["--bind", str(output_dir), "/output"])
    command.extend(["--", "/worker", *arguments])
    return subprocess.run(
        command,
        input=data,
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
        timeout=timeout,
        preexec_fn=limits,
        env={"PATH": os.defpath},
        check=False,
    )
