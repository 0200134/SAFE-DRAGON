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
