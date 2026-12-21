from pathlib import Path
import socket
import subprocess
import tempfile
import unittest
from unittest import mock

import sandbox
import validate


class SandboxTests(unittest.TestCase):
    def test_worker_cannot_read_or_write_host_files_or_reach_host_network(self):
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            secret = root / "secret"
            destination = root / "created"
            secret.write_text("test data", encoding="utf-8")
            source = root / "probe.c"
            binary = root / "probe"
            source.write_text(
                """
#include <arpa/inet.h>
#include <fcntl.h>
#include <stdlib.h>
#include <sys/socket.h>
#include <unistd.h>
int main(int argc, char **argv) {
    if (argc != 4) return 2;
    if (access(argv[1], R_OK) == 0) return 3;
    int file = open(argv[2], O_WRONLY | O_CREAT, 0600);
    if (file >= 0) { close(file); return 4; }
    if (access("/etc/passwd", R_OK) == 0) return 5;
    int sock = socket(AF_INET, SOCK_STREAM, 0);
    if (sock < 0) return 6;
    struct sockaddr_in addr = {0};
    addr.sin_family = AF_INET;
    addr.sin_port = htons((unsigned short)atoi(argv[3]));
    addr.sin_addr.s_addr = htonl(INADDR_LOOPBACK);
    int connected = connect(sock, (struct sockaddr *)&addr, sizeof(addr));
    close(sock);
    return connected == 0 ? 7 : 0;
}
""",
                encoding="utf-8",
            )
            subprocess.run(["cc", str(source), "-o", str(binary)], check=True)
            with socket.socket() as listener:
                listener.bind(("127.0.0.1", 0))
                listener.listen()
                port = listener.getsockname()[1]
                run_process = subprocess.run

                def capture_diagnostics(*args, **kwargs):
                    kwargs["stderr"] = subprocess.PIPE
                    return run_process(*args, **kwargs)

                with mock.patch.object(sandbox.subprocess, "run", capture_diagnostics):
                    result = sandbox.run(
                        binary,
                        [str(secret), str(destination), str(port)],
                        b"",
                        timeout=5,
                        limits=validate.limit_resources,
                    )
            self.assertEqual(
                result.returncode, 0, result.stderr.decode(errors="replace")
            )
            self.assertFalse(destination.exists())
            self.assertEqual(secret.read_text(encoding="utf-8"), "test data")

    def test_missing_sandbox_is_an_error(self):
        with mock.patch.object(sandbox, "BWRAP", Path("/nonexistent/bwrap")):
            with self.assertRaises(FileNotFoundError):
                sandbox.run(
                    Path("/usr/bin/true"),
                    [],
                    b"",
                    timeout=5,
                    limits=validate.limit_resources,
                )


if __name__ == "__main__":
    unittest.main()
