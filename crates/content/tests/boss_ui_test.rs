use std::path::PathBuf;
use talus_content::boss::{BossBarColor, BossBarDivision, BossStore};

#[test]
fn test_boss_bar_spawn_title_and_name_tag() {
    let mut store = BossStore::new();
    let bosses_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap()
        .join("content")
        .join("bosses");

    let count = store.load_bosses_dir(&bosses_dir).expect("must load bosses dir");
    assert!(count >= 1, "at least crypt-lord boss must be loaded");

    let mut boss = store.spawn_boss("crypt-lord", 42).expect("must spawn crypt-lord");

    // Check name tag & spawn title
    assert_eq!(boss.name_tag(), "Crypt Lord Malakar");
    assert_eq!(boss.spawn_title(), "Crypt Lord Awoken!");

    // Check initial boss bar in Phase 1
    let bar1 = boss.boss_bar();
    assert_eq!(bar1.title, "Crypt Lord Malakar");
    assert_eq!(bar1.health_percent, 1.0);
    assert_eq!(bar1.color, BossBarColor::Purple);
    assert_eq!(bar1.division, BossBarDivision::NoDivision);

    // Damage to 50% health -> transitions to Phase 2 (frenzy)
    boss.take_damage(50.0);
    let bar2 = boss.boss_bar();
    assert_eq!(bar2.title, "Crypt Lord Malakar");
    assert_eq!(bar2.health_percent, 0.5);
    assert_eq!(bar2.color, BossBarColor::Red);
    assert_eq!(bar2.division, BossBarDivision::SixNotches);
}
