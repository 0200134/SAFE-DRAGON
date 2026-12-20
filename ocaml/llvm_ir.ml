type return_type = I32 | Void

type func = {
  name : string;
  return_type : return_type;
  return_value : int32 option;
}

type module_ = { functions : func list }

type error = { line : int; message : string }

let is_name name =
  let valid_first = function 'a' .. 'z' | 'A' .. 'Z' | '_' -> true | _ -> false in
  let valid_rest = function
    | 'a' .. 'z' | 'A' .. 'Z' | '0' .. '9' | '_' -> true
    | _ -> false
  in
  String.length name > 0
  && valid_first name.[0]
  && (let rec loop i =
        i = String.length name || (valid_rest name.[i] && loop (i + 1))
      in
      loop 1)

let trim = String.trim

let meaningful_lines source =
  String.split_on_char '\n' source
  |> List.mapi (fun index text -> (index + 1, trim text))
  |> List.filter (fun (_, text) -> text <> "" && text.[0] <> ';')

let fail line message = Error { line; message }

let parse_i32 text =
  let length = String.length text in
  let first_digit =
    if length > 0 && (text.[0] = '-' || text.[0] = '+') then 1 else 0
  in
  let is_decimal =
    first_digit < length
    && (let rec loop i =
          i = length
          || ((text.[i] >= '0' && text.[i] <= '9') && loop (i + 1))
        in
        loop first_digit)
  in
  if not is_decimal then None
  else try Some (Int32.of_string text) with Failure _ -> None

let parse_header line text =
  let prefix = "define " in
  let plen = String.length prefix in
  let tlen = String.length text in
  if tlen < plen || String.sub text 0 plen <> prefix then
    fail line "expected function definition"
  else
    let signature = String.sub text plen (tlen - plen) in
    let slen = String.length signature in
    if slen < 3 || String.sub signature (slen - 2) 2 <> " {" then
      fail line "expected function definition ending in '{'"
    else
      let signature = String.sub signature 0 (slen - 2) in
      match String.split_on_char ' ' signature with
      | [ typ; named_args ] ->
          let return_type =
            match typ with
            | "i32" -> Ok I32
            | "void" -> Ok Void
            | _ -> fail line "supported return types are i32 and void"
          in
          (match return_type with
          | Error _ as err -> err
          | Ok return_type ->
              if String.length named_args < 4 || named_args.[0] <> '@' then
                fail line "expected '@' and function name"
              else
                match String.index_opt named_args '(' with
                | None -> fail line "expected function argument list"
                | Some open_paren ->
                    let name = String.sub named_args 1 (open_paren - 1) in
                    let args =
                      String.sub named_args (open_paren + 1)
                        (String.length named_args - open_paren - 1)
                    in
                    if not (is_name name) || args <> ")" then
                      fail line
                        "expected a valid function name and an empty argument list"
                    else Ok (name, return_type))
      | _ -> fail line "expected return type and function name"

let parse_module source =
  let lines = Array.of_list (meaningful_lines source) in
  let count = Array.length lines in
  let rec parse_functions index seen acc =
    if index = count then Ok { functions = List.rev acc }
    else
      let header_line, header = lines.(index) in
      match parse_header header_line header with
      | Error _ as err -> err
      | Ok (name, return_type) ->
          if List.mem name seen then
            fail header_line ("duplicate function '" ^ name ^ "'")
          else if index + 3 >= count then
            fail header_line "incomplete function definition"
          else
            let label_line, label = lines.(index + 1) in
            let return_line, return_instruction = lines.(index + 2) in
            let end_line, ending = lines.(index + 3) in
            if label <> "entry:" then
              fail label_line "expected the single 'entry:' block"
            else
              let parsed_return =
                match (return_type, return_instruction) with
                | Void, "ret void" -> Ok None
                | I32, text ->
                    let prefix = "ret i32 " in
                    let plen = String.length prefix in
                    if String.length text <= plen
                       || String.sub text 0 plen <> prefix
                    then fail return_line "expected 'ret i32 <constant>'"
                    else
                      let value_text =
                        String.sub text plen (String.length text - plen)
                      in
                      (match parse_i32 value_text with
                      | Some value -> Ok (Some value)
                      | None ->
                          fail return_line
                            "expected a signed 32-bit integer after 'ret i32'")
                | Void, _ ->
                    fail return_line "void function must return with 'ret void'"
              in
              (match parsed_return with
              | Error _ as err -> err
              | Ok return_value ->
                  if ending <> "}" then
                    fail end_line "expected '}' after return instruction"
                  else
                    let func = { name; return_type; return_value } in
                    parse_functions (index + 4) (name :: seen) (func :: acc))
  in
  parse_functions 0 [] []
