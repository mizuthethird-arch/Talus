use talus_content::entity::{EntityTagStore, NameColor, NamedEntity};

#[test]
fn named_entity_keeps_its_name_after_reload() {
    let path = std::env::temp_dir().join(format!("talus_named_reload_{}.tags", std::process::id()));
    let mut store = EntityTagStore::default();
    let entity = NamedEntity::new("Old Bram", NameColor::Gold).unwrap();
    store.set(7, entity.clone());
    store.save(&path).unwrap();
    drop(store);

    let restored = EntityTagStore::load(&path).unwrap();
    std::fs::remove_file(&path).unwrap();
    assert_eq!(restored.get(7), Some(&entity));
}
