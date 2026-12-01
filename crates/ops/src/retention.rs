use std::cmp::Reverse;
use std::collections::BTreeSet;
use std::io;

use crate::s3::{SnapshotRecord, invalid_data, prefix_for};

const DAILY_KEPT: usize = 7;
const WEEKLY_KEPT: usize = 4;
const SECONDS_PER_DAY: u64 = 86_400;
/** 1970-01-01 was a Thursday, so this shift makes weeks start on Monday (UTC). */
const DAYS_FROM_MONDAY_TO_EPOCH: u64 = 3;

/** Must match the tag filter in `infra/storage/lifecycle.json`, which is what deletes the objects. */
pub const EXPIRED_TAG: (&str, &str) = ("talus-retention", "expired");

pub trait RetentionStore {
    /** Tags every object under the prefix; a prefix with no objects is not an error. */
    fn tag(&self, prefix: &str, key: &str, value: &str) -> io::Result<()>;
}

/** Both lists are ordered newest first. */
pub struct Plan {
    pub keep: Vec<SnapshotRecord>,
    pub expire: Vec<SnapshotRecord>,
}

/**
 * Keeps the newest snapshot of each of the last 7 days and 4 weeks that have one, so an idle server never loses them.
 * One invalid or duplicate row rejects the whole list, so nothing is expired from a damaged table.
 */
pub fn plan(records: &[SnapshotRecord]) -> io::Result<Plan> {
    let mut ids = BTreeSet::new();
    let mut dated = Vec::new();
    for record in records {
        let invalid = || invalid_data("invalid snapshot record");
        if record.s3_key != prefix_for(&record.id)? || !ids.insert(&record.id) {
            return Err(invalid());
        }
        let created_at: u64 = record.created_at.parse().map_err(|_| invalid())?;
        let id: u128 = record.id.parse().map_err(|_| invalid())?;
        dated.push((created_at, id, record));
    }
    dated.sort_by_key(|(created_at, id, _)| Reverse((*created_at, *id)));

    let mut days = BTreeSet::new();
    let mut weeks = BTreeSet::new();
    let mut plan = Plan {
        keep: Vec::new(),
        expire: Vec::new(),
    };
    for (created_at, _, record) in dated {
        let day = created_at / SECONDS_PER_DAY;
        let week = (day + DAYS_FROM_MONDAY_TO_EPOCH) / 7;
        let daily = days.len() < DAILY_KEPT && days.insert(day);
        let weekly = weeks.len() < WEEKLY_KEPT && weeks.insert(week);
        let list = if daily || weekly {
            &mut plan.keep
        } else {
            &mut plan.expire
        };
        list.push(record.clone());
    }
    Ok(plan)
}

/** Only tags; the bucket's lifecycle rule deletes the tagged objects later. */
pub fn apply_retention(
    store: &impl RetentionStore,
    records: &[SnapshotRecord],
) -> io::Result<Plan> {
    let plan = plan(records)?;
    for record in &plan.expire {
        store.tag(&record.s3_key, EXPIRED_TAG.0, EXPIRED_TAG.1)?;
    }
    Ok(plan)
}
