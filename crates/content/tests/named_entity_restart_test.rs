use talus_content::entity::{EntityTagStore, NameColor, NamedEntity};

#[test]
fn displayed_names_match_after_two_restarts_and_per_entity_lookup() {
    let path =
        std::env::temp_dir().join(format!("talus_named_restart_{}.tags", std::process::id()));
    let uuids: [u128; 3] = [1, 2, 3];
    let mut store = EntityTagStore::default();
    for (uuid, color) in uuids
        .into_iter()
        .zip([NameColor::Gold, NameColor::Red, NameColor::Aqua])
    {
        let entity = NamedEntity::new(&format!("Villager {uuid}"), color)
            .unwrap()
            .with_title("Keeper of Zoë's Well")
            .unwrap();
        store.set(uuid, entity);
    }
    let displayed = |store: &EntityTagStore| -> Vec<String> {
        uuids
            .iter()
            .map(|uuid| store.get(*uuid).unwrap().display_name())
            .collect()
    };
    let before = displayed(&store);

    store.save(&path).unwrap();
    let first_restart = EntityTagStore::load(&path).unwrap();
    first_restart.save(&path).unwrap();
    let second_restart = EntityTagStore::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();

    assert_eq!(displayed(&first_restart), before);
    assert_eq!(displayed(&second_restart), before);
}
