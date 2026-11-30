use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::Path;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use crate::policy::SaveReason;

const TEMPORARY_PREFIX: &str = ".tmp-";

/** One `ops.save_log` row; `created_at` is in Unix seconds. */
#[derive(Debug, PartialEq, Eq)]
pub struct SaveRecord {
    pub id: String,
    pub snapshot_id: String,
    pub reason: SaveReason,
    pub duration_ms: u128,
    pub created_at: String,
}

impl SaveRecord {
    /** Every text value is generated here or fixed, so none needs JSON escaping. */
    fn to_json(&self) -> String {
        format!(
            "{{\"id\":\"{}\",\"snapshot_id\":\"{}\",\"reason\":\"{}\",\"duration_ms\":{},\"created_at\":\"{}\"}}\n",
            self.id,
            self.snapshot_id,
            self.reason.name(),
            self.duration_ms,
            self.created_at
        )
    }
}

/**
 * Copies the world to `<snapshots>/<snapshot_id>` through a temporary folder and appends to `save_log.jsonl`.
 * A killed save can leave only a `.tmp-` folder, which the next save removes.
 * The caller must stop the game from writing the world while this runs.
 */
pub fn save_snapshot(
    world: &Path,
    snapshots: &Path,
    reason: SaveReason,
) -> io::Result<SaveRecord> {
    let started = Instant::now();
    let world = world.canonicalize()?;
    if !world.is_dir() {
        return Err(io::Error::other("world is not a folder"));
    }
    fs::create_dir_all(snapshots)?;
    let snapshots = snapshots.canonicalize()?;
    if snapshots.starts_with(&world) {
        return Err(io::Error::other("snapshot folder is inside the world"));
    }

    let lock = File::create(snapshots.join(".lock"))?;
    lock.try_lock()
        .map_err(|_| io::Error::other("another save is running"))?;
    remove_leftovers(&snapshots)?;

    let since_epoch = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?;
    let snapshot_id = since_epoch.as_nanos().to_string();
    let temporary = snapshots.join(format!("{TEMPORARY_PREFIX}{snapshot_id}"));
    let published = copy_folder(&world, &temporary)
        .and_then(|()| fs::rename(&temporary, snapshots.join(&snapshot_id)));
    if let Err(error) = published {
        let _ = fs::remove_dir_all(&temporary);
        return Err(error);
    }
    sync_folder(&snapshots)?;

    let record = SaveRecord {
        id: format!("save-{snapshot_id}"),
        snapshot_id,
        reason,
        duration_ms: started.elapsed().as_millis(),
        created_at: since_epoch.as_secs().to_string(),
    };
    let mut log = OpenOptions::new()
        .create(true)
        .append(true)
        .open(snapshots.join("save_log.jsonl"))?;
    log.write_all(record.to_json().as_bytes())?;
    log.sync_all()?;
    Ok(record)
}

fn remove_leftovers(snapshots: &Path) -> io::Result<()> {
    for entry in fs::read_dir(snapshots)? {
        let entry = entry?;
        let is_temporary = entry
            .file_name()
            .to_string_lossy()
            .starts_with(TEMPORARY_PREFIX);
        if is_temporary && entry.file_type()?.is_dir() {
            fs::remove_dir_all(entry.path())?;
        }
    }
    Ok(())
}

/** Rejects links and special files, so a snapshot never reads outside the world. */
fn copy_folder(source: &Path, target: &Path) -> io::Result<()> {
    fs::create_dir(target)?;
    for entry in fs::read_dir(source)? {
        let entry = entry?;
        let kind = entry.file_type()?;
        let destination = target.join(entry.file_name());
        if kind.is_dir() {
            copy_folder(&entry.path(), &destination)?;
        } else if kind.is_file() {
            copy_file(&entry.path(), &destination)?;
        } else {
            return Err(io::Error::other("world contains a link or special file"));
        }
    }
    sync_folder(target)
}

fn copy_file(source: &Path, target: &Path) -> io::Result<()> {
    let mut reader = File::open(source)?;
    let mut writer = File::create_new(target)?;
    io::copy(&mut reader, &mut writer)?;
    writer.sync_all()
}

#[cfg(unix)]
fn sync_folder(folder: &Path) -> io::Result<()> {
    File::open(folder)?.sync_all()
}

#[cfg(not(unix))]
fn sync_folder(_folder: &Path) -> io::Result<()> {
    Ok(())
}
