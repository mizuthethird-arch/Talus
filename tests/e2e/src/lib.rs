//! Scripted bot that drives the content crate through its plugin commands, without a live server.

use std::cell::RefCell;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use talus_content::{
    BossInstance, BossStore, PackRegistry, QuestProgressEvent, QuestStore, QuestsPlugin,
};
use talus_contract::{
    BlockKind, BlockPos, CommandInvocation, PlayerId, PlayerMessenger, PluginContext, WorldView,
};

const BOT: PlayerId = PlayerId(77);

struct EmptyWorld;

impl WorldView for EmptyWorld {
    fn block_at(&self, _position: BlockPos) -> BlockKind {
        BlockKind(0)
    }
}

#[derive(Default)]
struct Inbox(RefCell<Vec<String>>);

impl PlayerMessenger for Inbox {
    fn send_message(&self, _player: PlayerId, message: &str) {
        self.0.borrow_mut().push(message.to_string());
    }
}

pub struct BotSession {
    store: Arc<Mutex<QuestStore>>,
    registry: PackRegistry,
    bosses: BossStore,
}

impl BotSession {
    pub fn start() -> Self {
        let mut quests = QuestStore::new();
        quests
            .load_quests_dir(&content_directory("quests"))
            .expect("quests must load");
        let store = Arc::new(Mutex::new(quests));
        let mut registry = PackRegistry::new();
        registry
            .register_plugin(&mut QuestsPlugin::from_shared(Arc::clone(&store)))
            .expect("quests plugin must register");
        let mut bosses = BossStore::new();
        bosses
            .load_bosses_dir(&content_directory("bosses"))
            .expect("bosses must load");
        Self {
            store,
            registry,
            bosses,
        }
    }

    /** Saves quest progress to disk, discards all in-memory state, and boots again from that file. */
    pub fn restart(self, save_file: &Path) -> Self {
        let progress = self
            .store
            .lock()
            .expect("quest store lock")
            .serialize_progress();
        std::fs::write(save_file, progress).expect("progress must save");
        drop(self);

        let rebooted = Self::start();
        let saved = std::fs::read_to_string(save_file).expect("progress must load");
        rebooted
            .store
            .lock()
            .expect("quest store lock")
            .deserialize_progress(&saved)
            .expect("saved progress must parse");
        rebooted
    }

    /** Runs `/quests` and returns every reply, one per line. */
    pub fn quests(&mut self, arguments: &[&str]) -> String {
        let (world, inbox) = (EmptyWorld, Inbox::default());
        let invocation = CommandInvocation {
            player: BOT,
            arguments,
        };
        let context = PluginContext::new(&world, &inbox);
        self.registry
            .dispatch_command("quests", &invocation, &context);
        inbox.0.into_inner().join("\n")
    }

    pub fn kill(&mut self, target: &str) -> bool {
        let event = QuestProgressEvent::Kill {
            target: target.to_string(),
        };
        self.store
            .lock()
            .expect("quest store lock")
            .on_quest_progress(BOT, &event)
    }

    pub fn spawn_boss(&self, id: &str) -> BossInstance {
        self.bosses.spawn_boss(id, 501).expect("boss must exist")
    }
}

fn content_directory(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../content")
        .join(name)
}
