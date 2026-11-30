use talus_content::entity::{EntityTagStore, NameColor, NamedEntity};

fn named(name: &str) -> NamedEntity {
    NamedEntity::new(name, NameColor::Gold).unwrap()
}

#[test]
fn display_name_includes_color_code_and_title() {
    let entity = named("Old Bram").with_title("the Ferryman").unwrap();
    assert_eq!(entity.display_name(), "\u{a7}6Old Bram, the Ferryman");
}

#[test]
fn rejects_hostile_or_out_of_range_names_and_titles() {
    let too_long = "a".repeat(65);
    for text in [
        "",
        "   ",
        "a\tb",
        "a\nb",
        "\u{a7}kHidden",
        too_long.as_str(),
    ] {
        assert!(
            NamedEntity::new(text, NameColor::White).is_err(),
            "{text:?}"
        );
        assert!(named("ok").with_title(text).is_err(), "{text:?}");
    }
    assert!(NamedEntity::new(&"a".repeat(64), NameColor::White).is_ok());
}

#[test]
fn rejects_invalid_tags() {
    for text in ["", "Has Space", "a,b", &"a".repeat(33)] {
        assert!(named("ok").add_tag(text).is_err(), "{text:?}");
    }
}

#[test]
fn limits_distinct_tags_to_sixteen() {
    let mut entity = named("ok");
    for index in 0..16 {
        entity.add_tag(&format!("tag_{index}")).unwrap();
    }
    assert!(entity.add_tag("tag_0").is_ok());
    assert!(entity.add_tag("one_more").is_err());
    assert!(entity.has_tag("tag_15"));
    assert!(!entity.has_tag("one_more"));
}

#[test]
fn every_color_title_and_tag_survives_serialization() {
    let mut store = EntityTagStore::default();
    for (index, color) in NameColor::ALL.into_iter().enumerate() {
        let mut entity = NamedEntity::new("Name", color)
            .unwrap()
            .with_title("Title")
            .unwrap();
        entity.add_tag("npc").unwrap();
        entity.add_tag("quest-giver").unwrap();
        store.set(index as u128, entity);
    }
    store.set(u128::MAX, named("Plain"));
    assert_eq!(EntityTagStore::deserialize(&store.serialize()), Ok(store));
}

#[test]
fn rejects_corrupt_saved_data() {
    for data in [
        "1\t6\tName",
        "x\t6\tName\t\t",
        "1\tz\tName\t\t",
        "1\t66\tName\t\t",
        "1\t6\t\t\t",
        "1\t6\tName\t\tBad Tag",
        "1\t6\tName\t\t\textra",
        "1\t6\tA\t\t\n1\t6\tB\t\t",
    ] {
        assert!(EntityTagStore::deserialize(data).is_err(), "{data:?}");
    }
}

#[test]
fn load_and_save_report_file_errors() {
    let missing = std::env::temp_dir()
        .join("talus_missing_dir")
        .join("names.tags");
    assert!(EntityTagStore::load(&missing).is_err());
    assert!(EntityTagStore::default().save(&missing).is_err());
}
