use std::fs;
use std::io;
use std::path::Path;

use crate::retention::plan;
use crate::s3::{ObjectStore, SnapshotRecord, download_snapshot, invalid_data};

pub struct Report {
    pub checked: usize,
    /** Snapshot id and what is wrong with it. */
    pub failures: Vec<(String, io::Error)>,
}

/**
 * Downloads and rehashes every snapshot retention keeps, using a new scratch folder that is removed afterwards.
 * Having nothing to check is an error, so an empty table never passes.
 */
pub fn verify_snapshots(
    store: &impl ObjectStore,
    records: &[SnapshotRecord],
    scratch: &Path,
) -> io::Result<Report> {
    let kept = plan(records)?.keep;
    if kept.is_empty() {
        return Err(invalid_data("no snapshot records"));
    }
    fs::create_dir(scratch)?;
    let mut failures = Vec::new();
    for record in &kept {
        let copy = scratch.join(&record.id);
        match download_snapshot(store, record, &copy) {
            Ok(()) => fs::remove_dir_all(copy)?,
            Err(error) => failures.push((record.id.clone(), error)),
        }
    }
    fs::remove_dir_all(scratch)?;
    Ok(Report {
        checked: kept.len(),
        failures,
    })
}
