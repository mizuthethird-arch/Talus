use talus_content::boss::{
    BossBarColor, BossBarDivision, BossDefinition, BossInstance, BossPhase, BossStore, LootDrop,
    LootTable,
};

#[test]
fn test_boss_lifecycle_failing_first() {
    let mut store = BossStore::new();
    let def = BossDefinition {
        id: "crypt-lord".to_string(),
        name: "Crypt Lord Malakar".to_string(),
        base_entity: "zombie".to_string(),
        spawn_title: "Crypt Lord Awoken!".to_string(),
        max_health: 100.0,
        phases: vec![
            BossPhase {
                phase_index: 1,
                name: "Phase 1 - Melee".to_string(),
                health_threshold_percent: 1.0,
                bar_color: BossBarColor::Purple,
                bar_division: BossBarDivision::NoDivision,
            },
            BossPhase {
                phase_index: 2,
                name: "Phase 2 - Frenzy".to_string(),
                health_threshold_percent: 0.5,
                bar_color: BossBarColor::Red,
                bar_division: BossBarDivision::SixNotches,
            },
        ],
        loot_table: LootTable {
            rolls: 1,
            drops: vec![
                LootDrop {
                    item_id: "minecraft:iron_ingot".to_string(),
                    min_count: 2,
                    max_count: 5,
                    chance: 1.0,
                },
                LootDrop {
                    item_id: "minecraft:diamond".to_string(),
                    min_count: 1,
                    max_count: 1,
                    chance: 1.0,
                },
            ],
        },
    };

    store.register_boss(def);

    // Spawn boss
    let mut boss = store.spawn_boss("crypt-lord", 1).expect("boss must spawn");
    assert_eq!(boss.current_phase().phase_index, 1);
    assert_eq!(boss.current_health, 100.0);
    assert_eq!(boss.boss_bar().title, "Crypt Lord Malakar");
    assert_eq!(boss.spawn_title(), "Crypt Lord Awoken!");

    // Damage boss into Phase 2
    boss.take_damage(60.0);
    assert_eq!(boss.current_health, 40.0);
    assert_eq!(boss.current_phase().phase_index, 2);
    assert_eq!(boss.boss_bar().color, BossBarColor::Red);

    // Kill boss and collect loot
    let drops = boss.take_damage(40.0);
    assert!(boss.is_dead());
    assert!(!drops.is_empty(), "boss loot must drop on death");
    assert!(drops.iter().any(|d| d.item_id == "minecraft:diamond"));
}
