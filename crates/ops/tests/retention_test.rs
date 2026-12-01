use talus_ops::retention::plan;
use talus_ops::s3::SnapshotRecord;

const DAY: u64 = 86_400;
/** Monday 2026-01-05 00:00 UTC. */
const MONDAY: u64 = 1_767_571_200;

fn record(id: u64, created_at: u64) -> SnapshotRecord {
    SnapshotRecord {
        id: id.to_string(),
        s3_key: format!("snapshots/{id}/"),
        checksum: "abc".into(),
        size: 1,
        created_at: created_at.to_string(),
        kind: "idle".into(),
    }
}

fn ids(records: &[SnapshotRecord]) -> Vec<u64> {
    records.iter().map(|r| r.id.parse().unwrap()).collect()
}

/** Two snapshots a day for six weeks: ids `day * 2` (01:00) and `day * 2 + 1` (23:00). */
fn six_weeks() -> Vec<SnapshotRecord> {
    (0..42)
        .flat_map(|day| {
            [
                record(day * 2, MONDAY + day * DAY + 3_600),
                record(day * 2 + 1, MONDAY + day * DAY + 23 * 3_600),
            ]
        })
        .collect()
}

#[test]
fn keeps_the_newest_of_seven_days_and_of_four_weeks_and_expires_the_rest() {
    let plan = plan(&six_weeks()).unwrap();
    // Days 35..=41 are the daily set; weeks end on days 41, 34, 27 and 20.
    assert_eq!(ids(&plan.keep), [83, 81, 79, 77, 75, 73, 71, 69, 55, 41]);
    assert_eq!(plan.expire.len(), 84 - 10);
    assert!(plan.expire.iter().all(|r| !plan.keep.contains(r)));
}

#[test]
fn line_order_does_not_change_the_result() {
    let mut reversed = six_weeks();
    reversed.reverse();
    assert_eq!(
        plan(&reversed).unwrap().keep,
        plan(&six_weeks()).unwrap().keep
    );
}

#[test]
fn days_and_weeks_without_snapshots_are_not_counted() {
    let sparse: Vec<_> = (0..9).map(|n| record(n, MONDAY + n * 30 * DAY)).collect();
    assert_eq!(ids(&plan(&sparse).unwrap().keep), [8, 7, 6, 5, 4, 3, 2]);
}

#[test]
fn a_week_starts_on_monday() {
    let mut records: Vec<_> = (0..7)
        .map(|n| record(10 + n, MONDAY + (30 + n) * DAY))
        .collect();
    records.push(record(1, MONDAY - 1));
    records.push(record(2, MONDAY));
    let keep = ids(&plan(&records).unwrap().keep);
    assert!(keep.contains(&1) && keep.contains(&2), "{keep:?}");
}

#[test]
fn nothing_expires_from_an_empty_or_single_record_list() {
    assert!(plan(&[]).unwrap().expire.is_empty());
    assert!(plan(&[record(1, MONDAY)]).unwrap().expire.is_empty());
}

#[test]
fn rejects_the_whole_list_for_a_bad_id_date_prefix_or_duplicate() {
    let mut bad_date = record(2, MONDAY);
    bad_date.created_at = "yesterday".into();
    let mut bad_prefix = record(2, MONDAY);
    bad_prefix.s3_key = "snapshots/".into();
    let mut bad_id = record(2, MONDAY);
    bad_id.id = "../2".into();
    for bad in [bad_date, bad_prefix, bad_id, record(1, MONDAY + DAY)] {
        assert!(plan(&[record(1, MONDAY), bad]).is_err());
    }
}
