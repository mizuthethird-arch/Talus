use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use talus_content::{
    on_quest_progress, PackRegistry, QuestProgressEvent, QuestState, QuestStore, QuestsPlugin,
};
use talus_contract::{
    BlockKind, BlockPos, CommandInvocation, CommandResult, PlayerId, PlayerMessenger,
    PluginContext, WorldView,
};

struct MockWorld;
impl WorldView for MockWorld {
    fn block_at(&self, _position: BlockPos) -> BlockKind {
        BlockKind(0)
    }
}

struct BotMessenger {
    inbox: Mutex<Vec<String>>,
}

impl BotMessenger {
    fn new() -> Self {
        Self {
            inbox: Mutex::new(Vec::new()),
        }
    }

    fn pop_all(&self) -> Vec<String> {
        let mut inbox = self.inbox.lock().unwrap();
        inbox.drain(..).collect()
    }
}

impl PlayerMessenger for BotMessenger {
    fn send_message(&self, _player: PlayerId, message: &str) {
        self.inbox.lock().unwrap().push(message.to_string());
    }
}

#[test]
fn bot_e2e_accept_kill_restart_turn_in_persists() {
    let bot_player = PlayerId(77);
    let world = MockWorld;
    let bot_comm = BotMessenger::new();
    let ctx = PluginContext::new(&world, &bot_comm);

    // 1. Initial server startup: load quests from content/quests
    let mut store = QuestStore::new();
    let quests_path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("content")
        .join("quests");

    let loaded_count = store.load_quests_dir(&quests_path).unwrap();
    assert!(loaded_count >= 1, "should load at least first-hunt quest");
    assert!(
        store.quests.contains_key("first-hunt"),
        "first-hunt quest must exist"
    );

    let shared_store = Arc::new(Mutex::new(store));
    let mut plugin = QuestsPlugin::from_shared(Arc::clone(&shared_store));
    let mut registry = PackRegistry::new();
    registry.register_plugin(&mut plugin).unwrap();

    // 2. Bot accepts quest via /quests accept first-hunt
    let res = registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player: bot_player,
            arguments: &["accept", "first-hunt"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = bot_comm.pop_all();
    assert!(msgs.iter().any(|m| m.contains("Quest accepted: first-hunt")));

    // 3. Bot kills 3 zombies
    for _ in 0..3 {
        let mut st = shared_store.lock().unwrap();
        on_quest_progress(
            &mut st,
            bot_player,
            &QuestProgressEvent::Kill {
                target: "zombie".to_string(),
            },
        );
    }

    {
        let st = shared_store.lock().unwrap();
        assert_eq!(
            st.get_state(bot_player, "first-hunt"),
            Some(&QuestState::ReadyToTurnIn)
        );
    }

    // 4. Server restart mid-quest: save progress and restore into new server instance
    let saved_data = {
        let st = shared_store.lock().unwrap();
        st.serialize_progress()
    };
    assert!(
        saved_data.contains("77:ready:first-hunt"),
        "progress should record ready state"
    );

    // --- RESTART DRILL: Fresh server boot ---
    let mut rebooted_store = QuestStore::new();
    rebooted_store.load_quests_dir(&quests_path).unwrap();
    rebooted_store.deserialize_progress(&saved_data).unwrap();

    assert_eq!(
        rebooted_store.get_state(bot_player, "first-hunt"),
        Some(&QuestState::ReadyToTurnIn),
        "bot progress must survive server restart"
    );

    let rebooted_shared = Arc::new(Mutex::new(rebooted_store));
    let mut rebooted_plugin = QuestsPlugin::from_shared(Arc::clone(&rebooted_shared));
    let mut rebooted_registry = PackRegistry::new();
    rebooted_registry
        .register_plugin(&mut rebooted_plugin)
        .unwrap();

    // 5. Bot checks journal after restart
    let res = rebooted_registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player: bot_player,
            arguments: &["journal"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = bot_comm.pop_all();
    assert!(
        msgs.iter().any(|m| m.contains("READY TO TURN IN")),
        "journal must show ready after restart"
    );

    // 6. Bot turns in quest via /quests turnin first-hunt
    let res = rebooted_registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player: bot_player,
            arguments: &["turnin", "first-hunt"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = bot_comm.pop_all();
    assert!(msgs.iter().any(|m| m.contains("Received 50 XP")));

    // 7. Second server restart: verify Completed state persists
    let final_saved = {
        let st = rebooted_shared.lock().unwrap();
        assert_eq!(
            st.get_state(bot_player, "first-hunt"),
            Some(&QuestState::Completed)
        );
        st.serialize_progress()
    };
    assert!(final_saved.contains("77:completed:first-hunt"));

    let mut final_store = QuestStore::new();
    final_store.load_quests_dir(&quests_path).unwrap();
    final_store.deserialize_progress(&final_saved).unwrap();
    assert_eq!(
        final_store.get_state(bot_player, "first-hunt"),
        Some(&QuestState::Completed)
    );
}
