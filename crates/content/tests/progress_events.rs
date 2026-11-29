use talus_content::{
    on_quest_progress, ObjectiveKind, QuestDefinition, QuestObjective, QuestProgressEvent,
    QuestState, QuestStore,
};
use talus_contract::PlayerId;

#[test]
fn progress_events_fired_from_kills_pickup_and_travel() {
    let mut store = QuestStore::new();
    let player = PlayerId(101);

    // Register a multi-objective quest
    store.register_quest(QuestDefinition {
        id: "adventurer-trial".to_string(),
        title: "Adventurer's Trial".to_string(),
        description: "Kill 2 spiders, collect 3 apples, and visit shrine".to_string(),
        objectives: vec![
            QuestObjective {
                id: "kill-spiders".to_string(),
                description: "Kill 2 spiders".to_string(),
                kind: ObjectiveKind::Kill {
                    target: "spider".to_string(),
                    required: 2,
                },
            },
            QuestObjective {
                id: "collect-apples".to_string(),
                description: "Collect 3 apples".to_string(),
                kind: ObjectiveKind::Pickup {
                    item: "apple".to_string(),
                    required: 3,
                },
            },
            QuestObjective {
                id: "visit-shrine".to_string(),
                description: "Reach the ancient shrine".to_string(),
                kind: ObjectiveKind::Travel {
                    location: "shrine".to_string(),
                },
            },
        ],
        reward_xp: 150,
    });

    store.accept_quest(player, "adventurer-trial").unwrap();

    // 1. Fire kill event
    let changed = on_quest_progress(
        &mut store,
        player,
        &QuestProgressEvent::Kill {
            target: "spider".to_string(),
        },
    );
    assert!(changed);
    assert_eq!(
        store.get_state(player, "adventurer-trial"),
        Some(&QuestState::Active {
            progress: vec![1, 0, 0]
        })
    );

    // 2. Fire pickup event
    let changed = on_quest_progress(
        &mut store,
        player,
        &QuestProgressEvent::Pickup {
            item: "apple".to_string(),
            count: 3,
        },
    );
    assert!(changed);
    assert_eq!(
        store.get_state(player, "adventurer-trial"),
        Some(&QuestState::Active {
            progress: vec![1, 3, 0]
        })
    );

    // 3. Fire second kill event
    on_quest_progress(
        &mut store,
        player,
        &QuestProgressEvent::Kill {
            target: "spider".to_string(),
        },
    );
    assert_eq!(
        store.get_state(player, "adventurer-trial"),
        Some(&QuestState::Active {
            progress: vec![2, 3, 0]
        })
    );

    // 4. Fire travel event
    let changed = on_quest_progress(
        &mut store,
        player,
        &QuestProgressEvent::Travel {
            location: "shrine".to_string(),
        },
    );
    assert!(changed);

    // All objectives fulfilled -> transitions to ReadyToTurnIn
    assert_eq!(
        store.get_state(player, "adventurer-trial"),
        Some(&QuestState::ReadyToTurnIn)
    );

    // Turn in
    let xp = store.turn_in(player, "adventurer-trial").unwrap();
    assert_eq!(xp, 150);
}
