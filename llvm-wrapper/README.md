# LLVM validation prototype

The Ada, Rust and OCaml worker programs invoke a shared C bridge to LLVM 18's
official C API (`LLVMParseIRInContext` and `LLVMVerifyModule`). The independent
worker uses SAFE-DRAGON's Rust subset parser; it is not LLVM.

On Ubuntu Linux x86_64 with bubblewrap 0.9 or later, LLVM 18 development
headers/libraries, Rust, GNAT, OCaml, a C compiler and Python 3 installed:

```sh
sh llvm-wrapper/build.sh /tmp/safe-dragon-wrapper-build
python3 llvm-wrapper/validate.py --workers /tmp/safe-dragon-wrapper-build input.ll
python3 llvm-wrapper/managed_build.py --workers /tmp/safe-dragon-wrapper-build -o output.o input.ll
LLVM_WRAPPER_WORKERS=/tmp/safe-dragon-wrapper-build python3 llvm-wrapper/test_wrapper.py
LLVM_WRAPPER_WORKERS=/tmp/safe-dragon-wrapper-build python3 llvm-wrapper/test_managed_build.py
python3 llvm-wrapper/test_sandbox.py
```

The managed build also needs `llc-18` (the LLVM 18 tools package); `--llc`
selects its executable, defaulting to `/usr/bin/llc-18`. It reads the input
once, validates those exact bytes, and then passes those bytes to LLVM for
native object generation. A failed validator or compiler returns nonzero and
does not publish an object. Existing output is left unchanged on failure;
callers **must** check the exit status rather than assume an existing object
is fresh. Successful output replaces the target atomically in its directory.
The output directory and compiler executable must be trusted.

The validator accepts at most 1 MiB and succeeds only when the independent
parser and all three LLVM workers succeed. Each worker and the object compiler
run in separate bubblewrap sandboxes with isolated network, process, user, IPC,
UTS and mount namespaces, no capabilities, and further user namespaces disabled.
They have a read-only executable, `/usr/lib`, `/usr/lib64` and `/etc/ld.so.cache`,
a private `/dev`, and an empty environment. The compiler alone receives a
private writable temporary output directory. CPU, address-space, file-size and
file-descriptor limits and wall-clock timeouts also apply. Bubblewrap at
`/usr/bin/bwrap` and kernel namespace support are required; failure to create a
sandbox rejects the build without unsandboxed fallback. Any failure, timeout,
or missing worker rejects the input.
Only the subset documented in the root README is accepted; LLVM supports much
more IR than the independent parser. Tests compare acceptance/rejection on a
small common corpus, not full semantic equivalence or compiler output.

**Security boundary:** the sandbox shares the host kernel, and read-only system
libraries may contain host-specific data. It has no seccomp syscall filtering,
cgroup process-count or total-memory limits, or protection against kernel
vulnerabilities. It is not a VM or sufficient isolation for hostile inputs on
its own. Workers, compiler, bubblewrap, their dependencies and the output
directory must be trusted and protected from replacement. The Linux namespace
policy on some hosts disables bubblewrap; on such hosts builds fail closed.

The managed build is an opt-in entry point and does not prevent direct
invocation of LLVM. CI exercises this path, but repository-side protections
and build-system integration are required to mandate it for a deployment. It
is not a formal verification, independent audit, or guarantee against LLVM
defects.
