use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

const LARGE_FILE_BYTES: u64 = 2 * 1024 * 1024 * 1024;

fn save_command(world: &Path, snapshots: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_talus-ops"));
    command.arg("save").arg(world).arg(snapshots).arg("manual");
    command.stdout(Stdio::null());
    command
}

fn folders(snapshots: &Path, is_temporary: bool) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(snapshots) else {
        return Vec::new();
    };
    entries
        .map(|entry| entry.unwrap().path())
        .filter(|path| path.is_dir())
        .filter(|path| {
            let name = path.file_name().unwrap().to_string_lossy().into_owned();
            name.starts_with(".tmp-") == is_temporary
        })
        .collect()
}

fn has_partial_copy(snapshots: &Path) -> bool {
    folders(snapshots, true)
        .iter()
        .any(|folder| fs::metadata(folder.join("region.bin")).is_ok_and(|file| file.len() > 0))
}

#[test]
fn a_killed_save_leaves_no_partial_snapshot_and_keeps_the_previous_one() {
    let root = std::env::temp_dir().join(format!("talus_ops_kill_{}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (world, snapshots) = (root.join("world"), root.join("snapshots"));
    fs::create_dir_all(&world).unwrap();
    fs::write(world.join("level.dat"), "first").unwrap();
    assert!(save_command(&world, &snapshots).status().unwrap().success());
    let previous = folders(&snapshots, false);
    let log = fs::read_to_string(snapshots.join("save_log.jsonl")).unwrap();

    fs::write(world.join("level.dat"), "second").unwrap();
    let large = fs::File::create(world.join("region.bin")).unwrap();
    large.set_len(LARGE_FILE_BYTES).unwrap();
    let mut save = save_command(&world, &snapshots).spawn().unwrap();
    let started = Instant::now();
    while !has_partial_copy(&snapshots) {
        assert!(
            started.elapsed() < Duration::from_secs(30),
            "no partial copy"
        );
        std::thread::sleep(Duration::from_millis(1));
    }
    save.kill().unwrap();
    assert!(
        !save.wait().unwrap().success(),
        "save ended before the kill"
    );

    assert_eq!(folders(&snapshots, false), previous);
    assert_eq!(
        fs::read_to_string(previous[0].join("level.dat")).unwrap(),
        "first"
    );
    assert_eq!(
        fs::read_to_string(snapshots.join("save_log.jsonl")).unwrap(),
        log
    );

    fs::remove_file(world.join("region.bin")).unwrap();
    assert!(save_command(&world, &snapshots).status().unwrap().success());
    assert!(
        folders(&snapshots, true).is_empty(),
        "leftover was not removed"
    );
    assert_eq!(folders(&snapshots, false).len(), 2);
    fs::remove_dir_all(root).unwrap();
}
