use std::sync::{Arc, Mutex};
use talus_content::{
    ObjectiveKind, PackRegistry, QuestDefinition, QuestObjective, QuestProgressEvent, QuestStore,
    QuestsPlugin,
};
use talus_contract::{
    BlockKind, BlockPos, CommandInvocation, CommandResult, PlayerId, PlayerMessenger,
    PluginContext, WorldView,
};

struct TestWorld;
impl WorldView for TestWorld {
    fn block_at(&self, _position: BlockPos) -> BlockKind {
        BlockKind(0)
    }
}

struct TestMessenger {
    sent: Mutex<Vec<(PlayerId, String)>>,
}

impl TestMessenger {
    fn new() -> Self {
        Self {
            sent: Mutex::new(Vec::new()),
        }
    }

    fn messages_for(&self, player: PlayerId) -> Vec<String> {
        let sent = self.sent.lock().unwrap();
        sent.iter()
            .filter(|(p, _)| *p == player)
            .map(|(_, m)| m.clone())
            .collect()
    }
}

impl PlayerMessenger for TestMessenger {
    fn send_message(&self, player: PlayerId, message: &str) {
        self.sent.lock().unwrap().push((player, message.to_string()));
    }
}

#[test]
fn journal_rendered_and_quests_command_lifecycle() {
    let mut store = QuestStore::new();
    store.register_quest(QuestDefinition {
        id: "wolf-tamer".to_string(),
        title: "Wolf Tamer".to_string(),
        description: "Befriend 1 wolf".to_string(),
        objectives: vec![QuestObjective {
            id: "tame-wolf".to_string(),
            description: "Tame 1 wolf".to_string(),
            kind: ObjectiveKind::Kill {
                target: "wolf".to_string(),
                required: 1,
            },
        }],
        reward_xp: 75,
    });

    let shared_store = Arc::new(Mutex::new(store));
    let mut plugin = QuestsPlugin::from_shared(Arc::clone(&shared_store));

    let mut registry = PackRegistry::new();
    registry.register_plugin(&mut plugin).unwrap();

    let world = TestWorld;
    let messenger = TestMessenger::new();
    let ctx = PluginContext::new(&world, &messenger);
    let player = PlayerId(88);

    // 1. Initial journal query (/quests)
    let res = registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player,
            arguments: &[],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = messenger.messages_for(player);
    assert!(msgs.iter().any(|m| m.contains("Quest Journal")));
    assert!(msgs.iter().any(|m| m.contains("No active quests")));

    // 2. Accept quest (/quests accept wolf-tamer)
    let res = registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player,
            arguments: &["accept", "wolf-tamer"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = messenger.messages_for(player);
    assert!(msgs.iter().any(|m| m.contains("Quest accepted: wolf-tamer")));

    // 3. Premature turn-in fails (/quests turnin wolf-tamer)
    let res = registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player,
            arguments: &["turnin", "wolf-tamer"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Failed(_)));

    // 4. Progress objective
    {
        let mut st = shared_store.lock().unwrap();
        st.record_progress(
            player,
            &QuestProgressEvent::Kill {
                target: "wolf".to_string(),
            },
        );
    }

    // 5. Successful turn-in (/quests turnin wolf-tamer)
    let res = registry.dispatch_command(
        "quests",
        &CommandInvocation {
            player,
            arguments: &["turnin", "wolf-tamer"],
        },
        &ctx,
    );
    assert!(matches!(res, CommandResult::Handled));
    let msgs = messenger.messages_for(player);
    assert!(msgs.iter().any(|m| m.contains("Received 75 XP")));
}
