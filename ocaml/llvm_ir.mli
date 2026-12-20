type return_type = I32 | Void

type func = {
  name : string;
  return_type : return_type;
  return_value : int32 option;
}

type module_ = { functions : func list }

type error = { line : int; message : string }

val parse_module : string -> (module_, error) result
