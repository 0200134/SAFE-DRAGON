# LLVM validation prototype

The Ada, Rust and OCaml worker programs invoke a shared C bridge to LLVM 18's
official C API (`LLVMParseIRInContext` and `LLVMVerifyModule`). The independent
worker uses SAFE-DRAGON's Rust subset parser; it is not LLVM. This initial
prototype validates input rather than compiling it.

On Linux with LLVM 18 development headers/libraries, Rust, GNAT, OCaml, a C
compiler and Python 3 installed:

```sh
sh llvm-wrapper/build.sh /tmp/safe-dragon-wrapper-build
python3 llvm-wrapper/validate.py --workers /tmp/safe-dragon-wrapper-build input.ll
LLVM_WRAPPER_WORKERS=/tmp/safe-dragon-wrapper-build python3 llvm-wrapper/test_wrapper.py
```

The validator accepts at most 1 MiB and succeeds only when the independent
parser and all three LLVM workers succeed. Each worker runs in a separate
process with CPU, address-space, file-size and file-descriptor limits, plus a
wall-clock timeout. Any failure, timeout, or missing worker rejects the input.
Only the subset documented in the root README is accepted; LLVM supports much
more IR than the independent parser. Tests compare acceptance/rejection on a
small common corpus, not full semantic equivalence or compiler output.

**Security boundary:** resource limits and a separate process are not a
sandbox. Workers retain the caller's filesystem and network access. Use an
OS-enforced sandbox with restricted filesystem, network, privileges and
processes before handling untrusted inputs. Worker executables and their
directory must be trusted and protected from replacement.

The validator is not integrated into a general compiler driver and does not
prevent direct invocation of LLVM or bypasses outside CI. CI runs its tests
before the release job, but validating arbitrary IR or gating a managed build
requires explicit integration and repository-side protections. It is not a
formal verification, independent audit, or guarantee against LLVM defects.
