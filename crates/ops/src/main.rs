use std::path::Path;
use std::process::ExitCode;
use talus_ops::policy::SaveReason;
use talus_ops::snapshot::save_snapshot;

const USAGE: &str =
    "usage: talus-ops save <world-folder> <snapshot-folder> <manual|first-join|populated|idle>";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    let [command, world, snapshots, reason] = &arguments[..] else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let reason = SaveReason::ALL
        .into_iter()
        .find(|known| reason == known.name());
    let Some(reason) = reason.filter(|_| command == "save") else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    match save_snapshot(Path::new(world), Path::new(snapshots), reason) {
        Ok(record) => {
            println!("saved snapshot {}", record.snapshot_id);
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("save failed: {error}");
            ExitCode::FAILURE
        }
    }
}
