#[path = "../tests/mock_s3/mod.rs"]
mod mock_s3;

use std::ffi::OsString;
use std::path::Path;
use std::process::ExitCode;
use std::{fs, io};

use mock_s3::MockS3Store;
use talus_ops::policy::SaveReason;
use talus_ops::s3::{download_snapshot, latest_record};
use talus_ops::snapshot::save_snapshot;

const USAGE: &str =
    "usage: talus-ops save <world-folder> <snapshot-folder> <manual|first-join|populated|idle>
       talus-ops restore <mock-s3-folder> <snapshots.jsonl> <new-world-folder>";

fn main() -> ExitCode {
    let arguments: Vec<_> = std::env::args_os().skip(1).collect();
    match &arguments[..] {
        [command, world, snapshots, reason] if command == "save" => save(world, snapshots, reason),
        [command, store, records, destination] if command == "restore" => {
            restore(store, Path::new(records), Path::new(destination))
        }
        _ => usage(),
    }
}

fn usage() -> ExitCode {
    eprintln!("{USAGE}");
    ExitCode::from(2)
}

fn save(world: &OsString, snapshots: &OsString, reason: &OsString) -> ExitCode {
    let reason = SaveReason::ALL
        .into_iter()
        .find(|known| reason == known.name());
    let Some(reason) = reason else {
        return usage();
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

/** Reads from the mock S3 folder store, because there is no real AWS adapter yet. */
fn restore(mock_s3_folder: &OsString, records: &Path, destination: &Path) -> ExitCode {
    let store = MockS3Store {
        root: mock_s3_folder.into(),
    };
    let restored: io::Result<String> = fs::read_to_string(records)
        .and_then(|text| latest_record(&text))
        .and_then(|record| download_snapshot(&store, &record, destination).map(|()| record.id));
    match restored {
        Ok(snapshot_id) => {
            println!("restored snapshot {snapshot_id}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("restore failed: {error}");
            ExitCode::FAILURE
        }
    }
}
