let expect_ok source =
  match Llvm_ir.parse_module source with
  | Ok module_ -> module_
  | Error error ->
      failwith
        (Printf.sprintf "unexpected error on line %d: %s" error.line
           error.message)

let expect_error source =
  match Llvm_ir.parse_module source with
  | Error error -> error
  | Ok _ -> failwith "expected parsing to fail"

let () =
  let module_ =
    expect_ok
      "; module comment\n\
       define i32 @answer() {\n\
       entry:\n\
       ret i32 -42\n\
       }\n\
       define void @nothing() {\n\
       entry:\n\
       ret void\n\
       }\n"
  in
  assert (List.length module_.functions = 2);
  assert ((List.hd module_.functions).return_value = Some (-42l));
  assert (
    (expect_error
       "define i32 @large() {\nentry:\nret i32 2147483648\n}\n")
      .line
    = 3);
  assert (
    String.length
      (expect_error
         "define void @same() {\nentry:\nret void\n}\n\
          define void @same() {\nentry:\nret void\n}\n")
        .message
    > 0)
