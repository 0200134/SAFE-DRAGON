use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReturnType {
    I32,
    Void,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Function {
    pub name: String,
    pub return_type: ReturnType,
    pub return_value: Option<i32>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Module {
    pub functions: Vec<Function>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub message: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for ParseError {}

fn error(line: usize, message: impl Into<String>) -> ParseError {
    ParseError {
        line,
        message: message.into(),
    }
}

fn is_name(name: &str) -> bool {
    let mut chars = name.chars();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == '_')
        && chars.all(|c| c.is_ascii_alphanumeric() || c == '_')
}

fn nonempty_lines(source: &str) -> impl Iterator<Item = (usize, &str)> {
    source.lines().enumerate().filter_map(|(index, line)| {
        let text = line.trim();
        if text.is_empty() || text.starts_with(';') {
            None
        } else {
            Some((index + 1, text))
        }
    })
}

/// Parse and validate the supported single-block LLVM IR subset.
pub fn parse_module(source: &str) -> Result<Module, ParseError> {
    let mut lines = nonempty_lines(source).peekable();
    let mut functions = Vec::new();
    let mut names = HashSet::new();

    while let Some((header_line, header)) = lines.next() {
        let signature = header
            .strip_prefix("define ")
            .and_then(|text| text.strip_suffix(" {"))
            .ok_or_else(|| error(header_line, "expected function definition"))?;
        let (return_type, name_and_args) = signature
            .split_once(" @")
            .ok_or_else(|| error(header_line, "expected '@' and function name"))?;
        let return_type = match return_type {
            "i32" => ReturnType::I32,
            "void" => ReturnType::Void,
            _ => {
                return Err(error(
                    header_line,
                    "supported return types are i32 and void",
                ))
            }
        };
        let (name, args) = name_and_args
            .split_once('(')
            .ok_or_else(|| error(header_line, "expected function argument list"))?;
        if !is_name(name) || args != ")" {
            return Err(error(
                header_line,
                "expected a valid function name and an empty argument list",
            ));
        }
        if !names.insert(name.to_owned()) {
            return Err(error(header_line, format!("duplicate function '{name}'")));
        }

        let (label_line, label) = lines
            .next()
            .ok_or_else(|| error(header_line, "expected 'entry:' block"))?;
        if label != "entry:" {
            return Err(error(label_line, "expected the single 'entry:' block"));
        }

        let (return_line, return_instruction) = lines
            .next()
            .ok_or_else(|| error(label_line, "expected a return instruction"))?;
        let return_value = match return_type {
            ReturnType::Void if return_instruction == "ret void" => None,
            ReturnType::Void => {
                return Err(error(
                    return_line,
                    "void function must return with 'ret void'",
                ))
            }
            ReturnType::I32 => {
                let value = return_instruction.strip_prefix("ret i32 ").ok_or_else(|| {
                    error(return_line, "i32 function must return an i32 constant")
                })?;
                Some(value.parse::<i32>().map_err(|_| {
                    error(
                        return_line,
                        "expected a signed 32-bit integer after 'ret i32'",
                    )
                })?)
            }
        };

        let (end_line, end) = lines
            .next()
            .ok_or_else(|| error(return_line, "expected '}' after return instruction"))?;
        if end != "}" {
            return Err(error(end_line, "expected '}' after return instruction"));
        }

        functions.push(Function {
            name: name.to_owned(),
            return_type,
            return_value,
        });
    }

    Ok(Module { functions })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_multiple_functions_and_ignores_full_line_comments() {
        let module = parse_module(
            "; a module comment\n\
             define i32 @answer() {\n\
             entry:\n\
             ret i32 -42\n\
             }\n\
             define void @nothing() {\n\
             entry:\n\
             ret void\n\
             }\n",
        )
        .unwrap();

        assert_eq!(module.functions.len(), 2);
        assert_eq!(module.functions[0].name, "answer");
        assert_eq!(module.functions[0].return_value, Some(-42));
        assert_eq!(module.functions[1].return_type, ReturnType::Void);
        assert_eq!(module.functions[1].return_value, None);
    }

    #[test]
    fn accepts_empty_module() {
        assert_eq!(parse_module("; empty\n").unwrap(), Module::default());
    }

    #[test]
    fn rejects_return_type_mismatch() {
        let error = parse_module("define i32 @bad() {\nentry:\nret void\n}\n").unwrap_err();
        assert!(error.message.contains("i32 function"));
    }

    #[test]
    fn rejects_duplicate_names() {
        let source = "define void @same() {\nentry:\nret void\n}\n\
                      define void @same() {\nentry:\nret void\n}\n";
        assert!(parse_module(source)
            .unwrap_err()
            .message
            .contains("duplicate function"));
    }

    #[test]
    fn rejects_out_of_range_constants() {
        let error =
            parse_module("define i32 @large() {\nentry:\nret i32 2147483648\n}\n").unwrap_err();
        assert!(error.message.contains("32-bit integer"));
    }
}
