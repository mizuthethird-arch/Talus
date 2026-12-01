use talus_content::DroppedItem;
use talus_e2e::BotSession;

#[test]
fn bot_walks_a_full_quest_and_a_full_boss_fight() {
    let mut bot = BotSession::start();

    assert!(
        bot.quests(&["accept", "first-hunt"])
            .contains("Quest accepted: first-hunt")
    );
    assert!(
        bot.quests(&["turnin", "first-hunt"])
            .contains("Objectives not complete")
    );
    for _ in 0..3 {
        assert!(bot.kill("zombie"));
    }
    assert!(bot.quests(&["journal"]).contains("READY TO TURN IN"));
    assert!(
        bot.quests(&["turnin", "first-hunt"])
            .contains("Received 50 XP")
    );
    assert!(bot.quests(&["journal"]).contains("Status: COMPLETED"));

    let mut boss = bot.spawn_boss("crypt-lord");
    assert_eq!(boss.current_phase().phase_index, 1);
    assert!(boss.take_damage(60.0).is_empty());
    assert_eq!(boss.current_phase().phase_index, 2);
    let drops = boss.take_damage(40.0);
    assert!(boss.is_dead());
    assert!(
        drops
            .iter()
            .any(|drop: &DroppedItem| drop.item_id == "minecraft:diamond")
    );
    assert!(boss.take_damage(1.0).is_empty());
}
