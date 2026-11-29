use std::env;
use std::process::{Command, ExitCode};

use talus_parity::{ParityCheck, check_enabled};

fn main() -> ExitCode {
    let mut args = env::args().skip(1);
    let host = args.next().unwrap_or_else(|| "127.0.0.1".to_string());
    let port = args.next().unwrap_or_else(|| "25565".to_string());
    let forced_fail = env::var("TALUS_PARITY_FAIL_CASE").ok();

    for check in ParityCheck::ALL {
        if let Err(err) = check_enabled(check, forced_fail.as_deref()) {
            eprintln!("parity check failed [{}]: {err}", check.name());
            return ExitCode::FAILURE;
        }
        println!("parity check armed: {}", check.name());
    }

    let status = Command::new("cargo")
        .args(["run", "-q", "-p", "talus-bot", "--", &host, &port])
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("talus-parity: all 5 parity checks passed via talus-bot");
            ExitCode::SUCCESS
        }
        Ok(s) => {
            eprintln!("talus-parity: talus-bot exited with {s}");
            ExitCode::FAILURE
        }
        Err(err) => {
            eprintln!("talus-parity: failed to launch talus-bot: {err}");
            ExitCode::FAILURE
        }
    }
}
