# SAFE-DRAGON

An incremental LLVM IR toolkit implemented in Ada, Rust, and OCaml.

## Milestone 1: tiny parser and validator

Each implementation accepts a deliberately small, line-oriented LLVM IR subset:

```llvm
define i32 @answer() {
entry:
  ret i32 42
}

define void @nothing() {
entry:
  ret void
}
```

The module may contain multiple functions. Function names must be unique,
functions take no arguments, and each function has exactly one `entry` block
with one return instruction. `i32` returns must contain a signed 32-bit
constant; `void` returns must use `ret void`. Blank lines and full-line `;`
comments are ignored. Function names use `[A-Za-z_][A-Za-z0-9_]*`. Unsupported
LLVM IR is rejected rather than silently accepted.

Implementations live in `rust/`, `ada/`, and `ocaml/`. The Rust parser has
automated unit tests (`cargo test --manifest-path rust/Cargo.toml`). OCaml uses
Dune (`dune runtest --root ocaml`); Ada's test can be built and run with
`gnatmake -Iada -o test_llvm_ir ada/test_llvm_ir.adb && ./test_llvm_ir`.

This is a first step, not a replacement for LLVM. Future increments can add
arguments, SSA values, instructions, multiple basic blocks, and richer
validation.

## Honey Penguin prototype

The separate `honey-penguin/` Rust project contains a loopback-only, low-
interaction HTTP sensor. See its README for run instructions and security
limitations.

## LLVM C API validation prototype

`llvm-wrapper/` provides Ada, Rust, and OCaml worker programs that call a
shared C bridge to LLVM 18's official C API for parsing and module verification.
The managed validator invokes those workers and the independent Rust subset
parser in separate, resource-limited bubblewrap sandboxes and rejects the input
if any worker fails. The opt-in managed build validates the same IR bytes before
generating a native object. See [`llvm-wrapper/README.md`](llvm-wrapper/README.md)
for setup, usage, and the important isolation and coverage limitations.

## CI and release

GitHub Actions checks formatting and runs Rust, OCaml, and Ada tests on pushes
and pull requests. Checkout initializes a SHA-256 Git repository and verifies
the exact event revision before running tests or building a release.
A push of a `v*` tag also publishes a Linux x86_64 Honey
Penguin archive and SHA-256 checksum to a GitHub Release, after tests succeed.
The release is not signed or attested and does not deploy to a server. Restrict
who can create release tags and review the release before distributing it.
