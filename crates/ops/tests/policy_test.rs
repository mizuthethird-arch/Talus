use std::time::Duration;
use talus_ops::policy::{SaveReason, SaveScheduler};

const SECOND: Duration = Duration::from_secs(1);
const POPULATED: Duration = Duration::from_secs(30 * 60);
const IDLE: Duration = Duration::from_secs(12 * 60 * 60);

/** The fake clock is a plain Duration since server start. */
const START: Duration = Duration::ZERO;

#[test]
fn saves_once_on_the_first_join_only() {
    let mut scheduler = SaveScheduler::new(START);
    assert_eq!(scheduler.due(SECOND), None);
    scheduler.player_joined();
    assert_eq!(scheduler.due(SECOND), Some(SaveReason::FirstJoin));
    scheduler.saved(SECOND);
    scheduler.player_left();
    scheduler.player_joined();
    assert_eq!(scheduler.due(SECOND * 2), None);
}

#[test]
fn saves_every_thirty_minutes_while_populated() {
    let mut scheduler = SaveScheduler::new(START);
    scheduler.player_joined();
    scheduler.saved(START);
    for round in 1..=3 {
        let deadline = POPULATED * round;
        assert_eq!(scheduler.due(deadline - SECOND), None);
        assert_eq!(scheduler.due(deadline), Some(SaveReason::Populated));
        scheduler.saved(deadline);
    }
}

#[test]
fn saves_every_twelve_hours_while_idle() {
    let mut scheduler = SaveScheduler::new(START);
    for round in 1..=2 {
        let deadline = IDLE * round;
        assert_eq!(scheduler.due(deadline - SECOND), None);
        assert_eq!(scheduler.due(deadline), Some(SaveReason::Idle));
        scheduler.saved(deadline);
    }
}

#[test]
fn stays_populated_until_the_last_player_leaves() {
    let mut scheduler = SaveScheduler::new(START);
    scheduler.player_joined();
    scheduler.player_joined();
    scheduler.saved(START);
    scheduler.player_left();
    assert_eq!(scheduler.due(POPULATED), Some(SaveReason::Populated));
    scheduler.player_left();
    assert_eq!(scheduler.due(POPULATED), None);
}

#[test]
fn an_extra_leave_does_not_break_the_player_count() {
    let mut scheduler = SaveScheduler::new(START);
    scheduler.player_left();
    scheduler.player_joined();
    scheduler.saved(START);
    assert_eq!(scheduler.due(POPULATED), Some(SaveReason::Populated));
}

#[test]
fn a_save_stays_due_until_it_succeeds() {
    let mut scheduler = SaveScheduler::new(START);
    scheduler.player_joined();
    assert_eq!(scheduler.due(SECOND), Some(SaveReason::FirstJoin));
    assert_eq!(scheduler.due(POPULATED * 2), Some(SaveReason::FirstJoin));
}

#[test]
fn a_clock_that_goes_backwards_triggers_nothing() {
    let mut scheduler = SaveScheduler::new(IDLE);
    assert_eq!(scheduler.due(START), None);
}
