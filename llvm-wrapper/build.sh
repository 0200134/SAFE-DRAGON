#!/bin/sh
set -eu

root=$(CDPATH= cd -- "$(dirname -- "$0")/.." && pwd)
out=${1:?usage: build.sh OUTPUT_DIR}
llvm_include=${LLVM_INCLUDE_DIR:-/usr/lib/llvm-18/include}
mkdir -p "$out"
out=$(CDPATH= cd -- "$out" && pwd)

cc -std=c11 -Wall -Wextra -Werror -I"$llvm_include" \
  -c "$root/llvm-wrapper/llvm_bridge.c" -o "$out/llvm_bridge.o"
cc -std=c11 -Wall -Wextra -Werror -I"$(ocamlc -where)" \
  -c "$root/llvm-wrapper/ocaml_bridge.c" -o "$out/ocaml_bridge.o"
rustc --edition=2021 "$root/llvm-wrapper/rust_worker.rs" \
  -C "link-arg=$out/llvm_bridge.o" -l LLVM-18 -o "$out/rust-worker"
gnatmake -q -I"$root/llvm-wrapper" -D "$out" \
  -o "$out/ada-worker" "$root/llvm-wrapper/ada_worker.adb" \
  -largs "$out/llvm_bridge.o" -lLLVM-18
ocamlc -c -o "$out/ocaml_worker.cmo" "$root/llvm-wrapper/ocaml_worker.ml"
ocamlc -o "$out/ocaml-worker" -custom "$out/ocaml_bridge.o" \
  "$out/llvm_bridge.o" "$out/ocaml_worker.cmo" -cclib -lLLVM-18
rustc --edition=2021 --crate-name llvm_ir --crate-type rlib \
  "$root/rust/src/lib.rs" -o "$out/libllvm_ir.rlib"
rustc --edition=2021 "$root/llvm-wrapper/independent_worker.rs" \
  --extern "llvm_ir=$out/libllvm_ir.rlib" -o "$out/independent-worker"
