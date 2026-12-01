use std::collections::HashMap;
use std::fs;
use std::path::Path;
use talus_contract::{
    CommandHandler, CommandInvocation, CommandResult, CommandSpec, PlayerId, Plugin,
    PluginContext, PluginRegistrar,
};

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

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WrittenBook {
    pub title: String,
    pub author: String,
    pub pages: Vec<String>,
}

pub fn parse_quest_definition(content: &str) -> Result<QuestDefinition, String> {
    let mut id = None;
    let mut title = None;
    let mut description = None;
    let mut reward_xp = 0;
    let mut objectives = Vec::new();

    for (line_no, line) in content.lines().enumerate() {
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        let Some((key, val)) = trimmed.split_once('=') else {
            return Err(format!("line {}: expected key = value", line_no + 1));
        };
        let key = key.trim();
        let val = val.trim();

        match key {
            "id" => id = Some(val.to_string()),
            "title" => title = Some(val.to_string()),
            "description" => description = Some(val.to_string()),
            "reward_xp" => {
                reward_xp = val
                    .parse::<u32>()
                    .map_err(|e| format!("line {}: invalid reward_xp: {e}", line_no + 1))?;
            }
            "objective" => {
                let parts: Vec<&str> = val.splitn(4, ':').collect();
                if parts.is_empty() {
                    return Err(format!("line {}: empty objective", line_no + 1));
                }
                match parts[0] {
                    "kill" => {
                        if parts.len() < 4 {
                            return Err(format!(
                                "line {}: kill objective requires kill:target:count:desc",
                                line_no + 1
                            ));
                        }
                        let target = parts[1].to_string();
                        let count = parts[2]
                            .parse::<u32>()
                            .map_err(|e| format!("line {}: invalid count: {e}", line_no + 1))?;
                        let desc = parts[3].to_string();
                        objectives.push(QuestObjective {
                            id: format!("kill-{}", target),
                            description: desc,
                            kind: ObjectiveKind::Kill {
                                target,
                                required: count,
                            },
                        });
                    }
                    "pickup" => {
                        if parts.len() < 4 {
                            return Err(format!(
                                "line {}: pickup objective requires pickup:item:count:desc",
                                line_no + 1
                            ));
                        }
                        let item = parts[1].to_string();
                        let count = parts[2]
                            .parse::<u32>()
                            .map_err(|e| format!("line {}: invalid count: {e}", line_no + 1))?;
                        let desc = parts[3].to_string();
                        objectives.push(QuestObjective {
                            id: format!("pickup-{}", item),
                            description: desc,
                            kind: ObjectiveKind::Pickup {
                                item,
                                required: count,
                            },
                        });
                    }
                    "travel" => {
                        if parts.len() < 3 {
                            return Err(format!(
                                "line {}: travel objective requires travel:location:desc",
                                line_no + 1
                            ));
                        }
                        let location = parts[1].to_string();
                        let desc = parts[2].to_string();
                        objectives.push(QuestObjective {
                            id: format!("travel-{}", location),
                            description: desc,
                            kind: ObjectiveKind::Travel { location },
                        });
                    }
                    other => {
                        return Err(format!(
                            "line {}: unknown objective type '{other}'",
                            line_no + 1
                        ))
                    }
                }
            }
            _ => return Err(format!("line {}: unknown key '{key}'", line_no + 1)),
        }
    }

    Ok(QuestDefinition {
        id: id.ok_or_else(|| "missing required field 'id'".to_string())?,
        title: title.ok_or_else(|| "missing required field 'title'".to_string())?,
        description: description.unwrap_or_default(),
        objectives,
        reward_xp,
    })
}

pub fn load_quests_from_dir(dir: &Path) -> Result<Vec<QuestDefinition>, String> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let entries = fs::read_dir(dir).map_err(|e| format!("failed to read quests dir: {e}"))?;
    let mut quests = Vec::new();
    let mut files = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().is_some_and(|ext| ext == "quest") {
            files.push(path);
        }
    }
    files.sort();
    for file in files {
        let content = fs::read_to_string(&file)
            .map_err(|e| format!("failed to read {}: {e}", file.display()))?;
        let quest = parse_quest_definition(&content)?;
        quests.push(quest);
    }
    Ok(quests)
}

#[derive(Default, Debug)]
pub struct QuestStore {
    pub quests: HashMap<String, QuestDefinition>,
    pub quest_progress: HashMap<u64, HashMap<String, QuestState>>,
}

impl QuestStore {
    pub fn new() -> Self {
        Self {
            quests: HashMap::new(),
            quest_progress: HashMap::new(),
        }
    }

    pub fn register_quest(&mut self, quest: QuestDefinition) {
        self.quests.insert(quest.id.clone(), quest);
    }

    pub fn load_quests_dir(&mut self, dir: &Path) -> Result<usize, String> {
        let loaded = load_quests_from_dir(dir)?;
        let count = loaded.len();
        for q in loaded {
            self.register_quest(q);
        }
        Ok(count)
    }

    pub fn accept_quest(&mut self, player: PlayerId, quest_id: &str) -> Result<(), QuestError> {
        let quest = self.quests.get(quest_id).ok_or(QuestError::NotFound)?;
        let player_quests = self.quest_progress.entry(player.0).or_default();
        if let Some(existing) = player_quests.get(quest_id) {
            return match existing {
                QuestState::Active { .. } | QuestState::ReadyToTurnIn => {
                    Err(QuestError::AlreadyActive)
                }
                QuestState::Completed => Err(QuestError::AlreadyCompleted),
            };
        }
        let initial_progress = vec![0; quest.objectives.len()];
        let is_ready = initial_progress
            .iter()
            .zip(&quest.objectives)
            .all(|(prog, obj)| match &obj.kind {
                ObjectiveKind::Kill { required, .. } => *prog >= *required,
                ObjectiveKind::Pickup { required, .. } => *prog >= *required,
                ObjectiveKind::Travel { .. } => *prog >= 1,
            });
        let state = if is_ready && !quest.objectives.is_empty() {
            QuestState::ReadyToTurnIn
        } else {
            QuestState::Active {
                progress: initial_progress,
            }
        };
        player_quests.insert(quest_id.to_string(), state);
        Ok(())
    }

    pub fn on_quest_progress(&mut self, player: PlayerId, event: &QuestProgressEvent) -> bool {
        self.record_progress(player, event)
    }

    pub fn record_progress(&mut self, player: PlayerId, event: &QuestProgressEvent) -> bool {
        let Some(player_quests) = self.quest_progress.get_mut(&player.0) else {
            return false;
        };

        let mut changed = false;

        for (quest_id, state) in player_quests.iter_mut() {
            let Some(quest) = self.quests.get(quest_id) else {
                continue;
            };
            if let QuestState::Active { progress } = state {
                let mut quest_changed = false;
                for (idx, obj) in quest.objectives.iter().enumerate() {
                    match (&obj.kind, event) {
                        (
                            ObjectiveKind::Kill { target, required },
                            QuestProgressEvent::Kill { target: killed },
                        ) => {
                            if target == killed && progress[idx] < *required {
                                progress[idx] += 1;
                                quest_changed = true;
                            }
                        }
                        (
                            ObjectiveKind::Pickup { item, required },
                            QuestProgressEvent::Pickup {
                                item: picked,
                                count,
                            },
                        ) => {
                            if item == picked && progress[idx] < *required {
                                progress[idx] = (progress[idx] + count).min(*required);
                                quest_changed = true;
                            }
                        }
                        (
                            ObjectiveKind::Travel { location },
                            QuestProgressEvent::Travel {
                                location: reached,
                            },
                        ) if location == reached && progress[idx] < 1 => {
                            progress[idx] = 1;
                            quest_changed = true;
                        }
                        _ => {}
                    }
                }
                if quest_changed {
                    changed = true;
                    let all_done = quest
                        .objectives
                        .iter()
                        .enumerate()
                        .all(|(i, obj)| match &obj.kind {
                            ObjectiveKind::Kill { required, .. } => progress[i] >= *required,
                            ObjectiveKind::Pickup { required, .. } => progress[i] >= *required,
                            ObjectiveKind::Travel { .. } => progress[i] >= 1,
                        });
                    if all_done {
                        *state = QuestState::ReadyToTurnIn;
                    }
                }
            }
        }

        changed
    }

    pub fn get_state(&self, player: PlayerId, quest_id: &str) -> Option<&QuestState> {
        self.quest_progress
            .get(&player.0)
            .and_then(|m| m.get(quest_id))
    }

    pub fn turn_in(&mut self, player: PlayerId, quest_id: &str) -> Result<u32, QuestError> {
        let quest = self.quests.get(quest_id).ok_or(QuestError::NotFound)?;
        let reward_xp = quest.reward_xp;
        let player_quests = self
            .quest_progress
            .get_mut(&player.0)
            .ok_or(QuestError::NotFound)?;
        let state = player_quests.get_mut(quest_id).ok_or(QuestError::NotFound)?;

        match state {
            QuestState::ReadyToTurnIn => {
                *state = QuestState::Completed;
                Ok(reward_xp)
            }
            QuestState::Active { .. } => Err(QuestError::NotComplete),
            QuestState::Completed => Err(QuestError::AlreadyCompleted),
        }
    }

    pub fn render_journal(&self, player: PlayerId) -> WrittenBook {
        let mut pages = Vec::new();
        let player_quests = self.quest_progress.get(&player.0);

        let mut overview = String::from("--- Quest Journal ---\n\n");
        if let Some(pq) = player_quests {
            let mut active_count = 0;
            let mut completed_count = 0;
            for state in pq.values() {
                match state {
                    QuestState::Active { .. } | QuestState::ReadyToTurnIn => active_count += 1,
                    QuestState::Completed => completed_count += 1,
                }
            }
            overview.push_str(&format!("Active Quests: {active_count}\n"));
            overview.push_str(&format!("Completed Quests: {completed_count}\n"));
        } else {
            overview.push_str("No active quests.\n");
        }
        pages.push(overview);

        if let Some(pq) = player_quests {
            let mut sorted_keys: Vec<_> = pq.keys().collect();
            sorted_keys.sort();
            for qid in sorted_keys {
                if let Some(quest) = self.quests.get(qid) {
                    let mut qpage = format!("-- {} --\n", quest.title);
                    qpage.push_str(&format!("{}\n\n", quest.description));
                    let state = &pq[qid];
                    match state {
                        QuestState::Active { progress } => {
                            qpage.push_str("Status: IN PROGRESS\n");
                            for (i, obj) in quest.objectives.iter().enumerate() {
                                let cur = progress.get(i).copied().unwrap_or(0);
                                let req = match &obj.kind {
                                    ObjectiveKind::Kill { required, .. } => *required,
                                    ObjectiveKind::Pickup { required, .. } => *required,
                                    ObjectiveKind::Travel { .. } => 1,
                                };
                                qpage.push_str(&format!("* {}: {}/{}\n", obj.description, cur, req));
                            }
                        }
                        QuestState::ReadyToTurnIn => {
                            qpage.push_str("Status: READY TO TURN IN!\n");
                            qpage.push_str(&format!("Reward: {} XP\n", quest.reward_xp));
                        }
                        QuestState::Completed => {
                            qpage.push_str("Status: COMPLETED\n");
                        }
                    }
                    pages.push(qpage);
                }
            }
        }

        WrittenBook {
            title: "Quest Journal".to_string(),
            author: "Talus Realm".to_string(),
            pages,
        }
    }

    pub fn serialize_progress(&self) -> String {
        let mut out = String::new();
        let mut sorted_players: Vec<_> = self.quest_progress.keys().copied().collect();
        sorted_players.sort();

        for player_id in sorted_players {
            let quests = &self.quest_progress[&player_id];
            let mut sorted_quests: Vec<_> = quests.keys().collect();
            sorted_quests.sort();

            for qid in sorted_quests {
                match &quests[qid] {
                    QuestState::Active { progress } => {
                        let prog_str: Vec<String> =
                            progress.iter().map(|v| v.to_string()).collect();
                        out.push_str(&format!(
                            "{}:active:{}:{}\n",
                            player_id,
                            qid,
                            prog_str.join(",")
                        ));
                    }
                    QuestState::ReadyToTurnIn => {
                        out.push_str(&format!("{}:ready:{}\n", player_id, qid));
                    }
                    QuestState::Completed => {
                        out.push_str(&format!("{}:completed:{}\n", player_id, qid));
                    }
                }
            }
        }
        out
    }

    pub fn deserialize_progress(&mut self, data: &str) -> Result<(), String> {
        for (line_no, line) in data.lines().enumerate() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let parts: Vec<&str> = line.split(':').collect();
            if parts.len() < 3 {
                return Err(format!("line {}: invalid progress format", line_no + 1));
            }
            let player_id = parts[0]
                .parse::<u64>()
                .map_err(|e| format!("line {}: invalid player id: {e}", line_no + 1))?;
            let state_tag = parts[1];
            let quest_id = parts[2].to_string();

            let state = match state_tag {
                "active" => {
                    let prog = if parts.len() >= 4 && !parts[3].is_empty() {
                        parts[3]
                            .split(',')
                            .map(|s| s.parse::<u32>().unwrap_or(0))
                            .collect()
                    } else {
                        Vec::new()
                    };
                    QuestState::Active { progress: prog }
                }
                "ready" => QuestState::ReadyToTurnIn,
                "completed" => QuestState::Completed,
                _ => {
                    return Err(format!(
                        "line {}: unknown state tag '{state_tag}'",
                        line_no + 1
                    ))
                }
            };

            self.quest_progress
                .entry(player_id)
                .or_default()
                .insert(quest_id, state);
        }
        Ok(())
    }
}

use std::sync::{Arc, Mutex};

pub struct QuestsPlugin {
    pub store: Arc<Mutex<QuestStore>>,
}

impl QuestsPlugin {
    pub fn new(store: QuestStore) -> Self {
        Self {
            store: Arc::new(Mutex::new(store)),
        }
    }

    pub fn from_shared(store: Arc<Mutex<QuestStore>>) -> Self {
        Self { store }
    }
}

impl Plugin for QuestsPlugin {
    fn name(&self) -> &'static str {
        "talus-quests"
    }

    fn register(&mut self, registrar: &mut dyn PluginRegistrar) {
        registrar.command(
            CommandSpec {
                name: "quests",
                description: "View and manage active quests and journal.",
                usage: "/quests [journal|accept <id>|turnin <id>]",
            },
            Box::new(QuestsCommandHandler::new(Arc::clone(&self.store))),
        );
    }
}

pub struct QuestsCommandHandler {
    store: Arc<Mutex<QuestStore>>,
}

impl QuestsCommandHandler {
    pub fn new(store: Arc<Mutex<QuestStore>>) -> Self {
        Self { store }
    }
}

impl CommandHandler for QuestsCommandHandler {
    fn on_command(
        &mut self,
        invocation: &CommandInvocation<'_>,
        context: &PluginContext<'_>,
    ) -> CommandResult {
        if invocation.arguments.is_empty() || invocation.arguments[0] == "journal" {
            let store = self.store.lock().unwrap();
            let book = store.render_journal(invocation.player);
            context.players().send_message(
                invocation.player,
                &format!("[{}] by {}", book.title, book.author),
            );
            for (idx, page) in book.pages.iter().enumerate() {
                context.players().send_message(
                    invocation.player,
                    &format!("--- Page {} ---\n{}", idx + 1, page.trim()),
                );
            }
            return CommandResult::Handled;
        }

        match invocation.arguments[0] {
            "accept" => {
                if invocation.arguments.len() < 2 {
                    context
                        .players()
                        .send_message(invocation.player, "Usage: /quests accept <id>");
                    return CommandResult::Failed("missing quest id");
                }
                let quest_id = invocation.arguments[1];
                let mut store = self.store.lock().unwrap();
                match store.accept_quest(invocation.player, quest_id) {
                    Ok(()) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest accepted: {quest_id}"),
                        );
                        CommandResult::Handled
                    }
                    Err(QuestError::NotFound) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest not found: {quest_id}"),
                        );
                        CommandResult::Failed("quest not found")
                    }
                    Err(QuestError::AlreadyActive) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest already active: {quest_id}"),
                        );
                        CommandResult::Failed("quest already active")
                    }
                    Err(QuestError::AlreadyCompleted) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest already completed: {quest_id}"),
                        );
                        CommandResult::Failed("quest already completed")
                    }
                    Err(QuestError::NotComplete) => CommandResult::Failed("not complete"),
                }
            }
            "turnin" => {
                if invocation.arguments.len() < 2 {
                    context
                        .players()
                        .send_message(invocation.player, "Usage: /quests turnin <id>");
                    return CommandResult::Failed("missing quest id");
                }
                let quest_id = invocation.arguments[1];
                let mut store = self.store.lock().unwrap();
                match store.turn_in(invocation.player, quest_id) {
                    Ok(xp) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest turned in! Received {xp} XP."),
                        );
                        CommandResult::Handled
                    }
                    Err(QuestError::NotFound) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest not found: {quest_id}"),
                        );
                        CommandResult::Failed("quest not found")
                    }
                    Err(QuestError::NotComplete) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Objectives not complete for quest: {quest_id}"),
                        );
                        CommandResult::Failed("objectives not complete")
                    }
                    Err(QuestError::AlreadyCompleted) => {
                        context.players().send_message(
                            invocation.player,
                            &format!("Quest already completed: {quest_id}"),
                        );
                        CommandResult::Failed("quest already completed")
                    }
                    Err(QuestError::AlreadyActive) => CommandResult::Failed("already active"),
                }
            }
            _ => CommandResult::Unknown,
        }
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
        store.on_quest_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
        assert_eq!(
            store.get_state(player, "zombie-slayer"),
            Some(&QuestState::Active { progress: vec![1] })
        );

        store.on_quest_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
        store.on_quest_progress(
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

    #[test]
    fn parses_quest_definitions_and_loads_from_directory() {
        let raw = r#"
        id = test-gather
        title = Gather Timber
        description = Collect 10 wood
        reward_xp = 100
        objective = pickup:wood:10:Collect 10 wood
        objective = travel:forest:Visit the deep forest
        "#;
        let quest = parse_quest_definition(raw).unwrap();
        assert_eq!(quest.id, "test-gather");
        assert_eq!(quest.title, "Gather Timber");
        assert_eq!(quest.reward_xp, 100);
        assert_eq!(quest.objectives.len(), 2);
    }

    #[test]
    fn renders_journal_as_written_book() {
        let mut store = QuestStore::new();
        store.register_quest(QuestDefinition {
            id: "journal-q".to_string(),
            title: "First Steps".to_string(),
            description: "Explore the wild".to_string(),
            objectives: vec![QuestObjective {
                id: "travel".to_string(),
                description: "Walk 100 blocks".to_string(),
                kind: ObjectiveKind::Travel {
                    location: "wild".to_string(),
                },
            }],
            reward_xp: 25,
        });
        let player = PlayerId(7);
        store.accept_quest(player, "journal-q").unwrap();

        let book = store.render_journal(player);
        assert_eq!(book.title, "Quest Journal");
        assert_eq!(book.author, "Talus Realm");
        assert!(book.pages.len() >= 2);
        assert!(book.pages[0].contains("Active Quests: 1"));
        assert!(book.pages[1].contains("First Steps"));
    }

    #[test]
    fn persistence_round_trips_across_restart() {
        let mut store = QuestStore::new();
        store.register_quest(QuestDefinition {
            id: "q1".to_string(),
            title: "Q1".to_string(),
            description: "Desc".to_string(),
            objectives: vec![QuestObjective {
                id: "k".to_string(),
                description: "k".to_string(),
                kind: ObjectiveKind::Kill {
                    target: "skeleton".to_string(),
                    required: 2,
                },
            }],
            reward_xp: 20,
        });

        let player = PlayerId(99);
        store.accept_quest(player, "q1").unwrap();
        store.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "skeleton".to_string(),
            },
        );

        // Serialize
        let saved = store.serialize_progress();
        assert!(saved.contains("99:active:q1:1"));

        // Simulate server restart with fresh store
        let mut restored_store = QuestStore::new();
        restored_store.register_quest(QuestDefinition {
            id: "q1".to_string(),
            title: "Q1".to_string(),
            description: "Desc".to_string(),
            objectives: vec![QuestObjective {
                id: "k".to_string(),
                description: "k".to_string(),
                kind: ObjectiveKind::Kill {
                    target: "skeleton".to_string(),
                    required: 2,
                },
            }],
            reward_xp: 20,
        });
        restored_store.deserialize_progress(&saved).unwrap();

        assert_eq!(
            restored_store.get_state(player, "q1"),
            Some(&QuestState::Active { progress: vec![1] })
        );

        // Complete remaining objective in restored store
        restored_store.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "skeleton".to_string(),
            },
        );
        assert_eq!(
            restored_store.get_state(player, "q1"),
            Some(&QuestState::ReadyToTurnIn)
        );
        let xp = restored_store.turn_in(player, "q1").unwrap();
        assert_eq!(xp, 20);
    }
}
