use talus_e2e::BotSession;

#[test]
fn death_mid_quest_keeps_progress_and_gives_no_boss_loot() {
    let mut bot = BotSession::start();
    bot.quests(&["accept", "first-hunt"]);
    assert!(bot.kill("zombie"));
    assert!(bot.kill("zombie"));

    let mut boss = bot.spawn_boss("crypt-lord");
    assert!(boss.take_damage(60.0).is_empty());
    assert!(!boss.is_dead());
    drop(boss);

    assert!(bot.quests(&["journal"]).contains("Kill 3 zombies: 2/3"));
    assert!(
        bot.quests(&["accept", "first-hunt"])
            .contains("Quest already active")
    );
    assert!(
        bot.quests(&["turnin", "first-hunt"])
            .contains("Objectives not complete")
    );

    assert_eq!(bot.spawn_boss("crypt-lord").current_health, 100.0);
    assert!(bot.kill("zombie"));
    assert!(
        bot.quests(&["turnin", "first-hunt"])
            .contains("Received 50 XP")
    );
}
