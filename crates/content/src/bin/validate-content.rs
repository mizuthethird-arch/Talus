use std::path::Path;
use std::process::ExitCode;
use talus_content::validate::validate_pack;

fn main() -> ExitCode {
    let packs: Vec<_> = std::env::args_os().skip(1).collect();
    if packs.is_empty() {
        eprintln!("usage: validate-content <pack-folder>...");
        return ExitCode::from(2);
    }
    let mut is_valid = true;
    for pack in &packs {
        let violations = validate_pack(Path::new(pack));
        if violations.is_empty() {
            println!("OK {pack:?}");
            continue;
        }
        is_valid = false;
        for violation in violations {
            eprintln!("FAIL {pack:?}: {violation}");
        }
    }
    if is_valid {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}
