use talus_e2e::BotSession;

#[test]
fn restart_mid_quest_restores_progress_from_disk() {
    let save_file = std::env::temp_dir().join(format!("talus_e2e_restart_{}", std::process::id()));
    let mut bot = BotSession::start();
    bot.quests(&["accept", "first-hunt"]);
    assert!(bot.kill("zombie"));
    assert!(bot.kill("zombie"));

    let mut bot = bot.restart(&save_file);
    std::fs::remove_file(&save_file).unwrap();

    assert!(bot.quests(&["journal"]).contains("Kill 3 zombies: 2/3"));
    assert!(bot.kill("zombie"));
    assert!(
        bot.quests(&["turnin", "first-hunt"])
            .contains("Received 50 XP")
    );
}
