#include <caml/mlvalues.h>

int safe_dragon_verify_stdin(void);

CAMLprim value safe_dragon_ocaml_verify(value unit) {
    (void)unit;
    return Val_int(safe_dragon_verify_stdin());
}
