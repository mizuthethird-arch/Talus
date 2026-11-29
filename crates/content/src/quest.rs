use talus_contract::PlayerId;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ObjectiveKind {
    Kill { target: String, required: u32 },
    Pickup { item: String, required: u32 },
    Travel { location: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestObjective {
    pub id: String,
    pub description: String,
    pub kind: ObjectiveKind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct QuestDefinition {
    pub id: String,
    pub title: String,
    pub description: String,
    pub objectives: Vec<QuestObjective>,
    pub reward_xp: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestState {
    Active { progress: Vec<u32> },
    ReadyToTurnIn,
    Completed,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum QuestProgressEvent {
    Kill { target: String },
    Pickup { item: String, count: u32 },
    Travel { location: String },
}

#[derive(Debug, PartialEq, Eq)]
pub enum QuestError {
    NotFound,
    AlreadyActive,
    AlreadyCompleted,
    NotComplete,
}

#[derive(Default)]
pub struct QuestStore {
    // Initial stub for TDD red phase
}

impl QuestStore {
    pub fn new() -> Self {
        Self {}
    }

    pub fn register_quest(&mut self, _quest: QuestDefinition) {}

    pub fn accept_quest(&mut self, _player: PlayerId, _quest_id: &str) -> Result<(), QuestError> {
        // Failing stub for red phase
        Err(QuestError::NotFound)
    }

    pub fn record_progress(&mut self, _player: PlayerId, _event: &QuestProgressEvent) -> bool {
        false
    }

    pub fn get_state(&self, _player: PlayerId, _quest_id: &str) -> Option<&QuestState> {
        None
    }

    pub fn turn_in(&mut self, _player: PlayerId, _quest_id: &str) -> Result<u32, QuestError> {
        Err(QuestError::NotComplete)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quest_lifecycle_accept_progress_turn_in() {
        let mut store = QuestStore::new();
        store.register_quest(QuestDefinition {
            id: "zombie-slayer".to_string(),
            title: "Zombie Slayer".to_string(),
            description: "Slay 3 zombies".to_string(),
            objectives: vec![QuestObjective {
                id: "kill-zombies".to_string(),
                description: "Kill 3 zombies".to_string(),
                kind: ObjectiveKind::Kill {
                    target: "zombie".to_string(),
                    required: 3,
                },
            }],
            reward_xp: 50,
        });

        let player = PlayerId(42);

        // 1. Accept quest
        store
            .accept_quest(player, "zombie-slayer")
            .expect("quest should be accepted");
        assert_eq!(
            store.get_state(player, "zombie-slayer"),
            Some(&QuestState::Active { progress: vec![0] })
        );

        // 2. Progress quest
        store.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
        assert_eq!(
            store.get_state(player, "zombie-slayer"),
            Some(&QuestState::Active { progress: vec![1] })
        );

        store.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
        store.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
        assert_eq!(
            store.get_state(player, "zombie-slayer"),
            Some(&QuestState::ReadyToTurnIn)
        );

        // 3. Turn in quest
        let xp = store
            .turn_in(player, "zombie-slayer")
            .expect("turn in should succeed");
        assert_eq!(xp, 50);
        assert_eq!(
            store.get_state(player, "zombie-slayer"),
            Some(&QuestState::Completed)
        );
    }
}
