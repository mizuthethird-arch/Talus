use std::time::Duration;

const POPULATED_INTERVAL: Duration = Duration::from_secs(30 * 60);
const IDLE_INTERVAL: Duration = Duration::from_secs(12 * 60 * 60);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveReason {
    Manual,
    FirstJoin,
    Populated,
    Idle,
}

impl SaveReason {
    pub const ALL: [Self; 4] = [Self::Manual, Self::FirstJoin, Self::Populated, Self::Idle];

    pub fn name(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::FirstJoin => "first-join",
            Self::Populated => "populated",
            Self::Idle => "idle",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum FirstJoin {
    NotSeen,
    Due,
    Saved,
}

/** Takes the time since server start from the caller; "first join" means the first one since that start. */
pub struct SaveScheduler {
    last_save: Duration,
    players: u32,
    first_join: FirstJoin,
}

impl SaveScheduler {
    pub fn new(now: Duration) -> Self {
        Self {
            last_save: now,
            players: 0,
            first_join: FirstJoin::NotSeen,
        }
    }

    pub fn player_joined(&mut self) {
        self.players = self.players.saturating_add(1);
        if self.first_join == FirstJoin::NotSeen {
            self.first_join = FirstJoin::Due;
        }
    }

    pub fn player_left(&mut self) {
        self.players = self.players.saturating_sub(1);
    }

    /** Keeps returning a reason until `saved` is called, so a failed save is retried. */
    pub fn due(&self, now: Duration) -> Option<SaveReason> {
        if self.first_join == FirstJoin::Due {
            return Some(SaveReason::FirstJoin);
        }
        let (interval, reason) = if self.players > 0 {
            (POPULATED_INTERVAL, SaveReason::Populated)
        } else {
            (IDLE_INTERVAL, SaveReason::Idle)
        };
        (now.saturating_sub(self.last_save) >= interval).then_some(reason)
    }

    pub fn saved(&mut self, now: Duration) {
        self.last_save = now;
        if self.first_join == FirstJoin::Due {
            self.first_join = FirstJoin::Saved;
        }
    }
}
