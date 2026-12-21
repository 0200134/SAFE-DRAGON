external verify_stdin : unit -> int = "safe_dragon_ocaml_verify"

let () = exit (verify_stdin ())
