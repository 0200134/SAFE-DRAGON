use std::process::ExitCode;

extern "C" {
    fn safe_dragon_verify_stdin() -> std::ffi::c_int;
}

fn main() -> ExitCode {
    // The bridge reads bounded input and owns all LLVM allocations.
    let result = unsafe { safe_dragon_verify_stdin() };
    match result {
        0 => ExitCode::SUCCESS,
        1 => ExitCode::from(1),
        _ => ExitCode::from(2),
    }
}
