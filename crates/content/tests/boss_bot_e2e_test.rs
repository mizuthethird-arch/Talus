use std::path::PathBuf;
use std::sync::Mutex;
use talus_content::boss::{BossBarColor, BossBarDivision, BossStore, DroppedItem};
use talus_contract::{BlockKind, BlockPos, PlayerId, PlayerMessenger, PluginContext, WorldView};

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

/// Simulated Bot Agent that fights the boss
struct BotCombatAgent {
    pub player_id: PlayerId,
    pub recorded_drops: Vec<DroppedItem>,
}

impl BotCombatAgent {
    fn new(player_id: PlayerId) -> Self {
        Self {
            player_id,
            recorded_drops: Vec::new(),
        }
    }

    fn attack_boss(&mut self, boss: &mut talus_content::boss::BossInstance, damage: f32) {
        let drops = boss.take_damage(damage);
        if !drops.is_empty() {
            self.recorded_drops.extend(drops);
        }
    }
}

#[test]
fn bot_e2e_fights_boss_and_records_drops() {
    let bot_player = PlayerId(99);
    let world = MockWorld;
    let bot_comm = BotMessenger::new();
    let ctx = PluginContext::new(&world, &bot_comm);

    // 1. Load boss definition from content/bosses/
    let mut store = BossStore::new();
    let bosses_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("content")
        .join("bosses");

    let count = store.load_bosses_dir(&bosses_dir).expect("must load bosses dir");
    assert!(count >= 1, "must load at least one boss definition");

    // 2. Spawn Crypt Lord boss
    let mut boss = store
        .spawn_boss("crypt-lord", 501)
        .expect("crypt-lord boss must exist");

    // Notify bot of boss spawn title and announce
    ctx.players().send_message(
        bot_player,
        &format!("[TITLE] {}", boss.spawn_title()),
    );
    let msgs = bot_comm.pop_all();
    assert_eq!(msgs.len(), 1);
    assert!(msgs[0].contains("Crypt Lord Awoken!"));

    // Verify initial boss bar
    let bar_initial = boss.boss_bar();
    assert_eq!(bar_initial.title, "Crypt Lord Malakar");
    assert_eq!(bar_initial.health_percent, 1.0);
    assert_eq!(bar_initial.color, BossBarColor::Purple);
    assert_eq!(bar_initial.division, BossBarDivision::NoDivision);

    let mut bot = BotCombatAgent::new(bot_player);

    // 3. Bot strikes boss with Phase 1 attacks (dealing 60 damage total)
    // Damage from 100 -> 40 (< 50% health), transitioning to Phase 2 Frenzy
    bot.attack_boss(&mut boss, 60.0);
    assert_eq!(boss.current_health, 40.0);
    assert!(!boss.is_dead());
    assert_eq!(boss.current_phase().phase_index, 2);

    let bar_frenzy = boss.boss_bar();
    assert_eq!(bar_frenzy.health_percent, 0.4);
    assert_eq!(bar_frenzy.color, BossBarColor::Red);
    assert_eq!(bar_frenzy.division, BossBarDivision::SixNotches);

    // 4. Bot finishes boss off in Phase 2 (dealing remaining 40 damage)
    bot.attack_boss(&mut boss, 40.0);
    assert!(boss.is_dead());
    assert_eq!(boss.current_health, 0.0);

    // 5. Bot records drops and confirms vanilla loot items
    assert!(
        !bot.recorded_drops.is_empty(),
        "bot must have collected boss drops on kill"
    );
    assert!(
        bot.recorded_drops
            .iter()
            .any(|drop| drop.item_id == "minecraft:diamond"),
        "boss drops must contain minecraft:diamond"
    );
    assert!(
        bot.recorded_drops
            .iter()
            .any(|drop| drop.item_id == "minecraft:iron_ingot"),
        "boss drops must contain minecraft:iron_ingot"
    );

    // Verify every single drop is a strictly vanilla item
    assert_eq!(bot.player_id, bot_player);
    for drop in &bot.recorded_drops {
        assert!(
            talus_content::is_vanilla_item(&drop.item_id),
            "drop item must be vanilla: {}",
            drop.item_id
        );
    }
}
