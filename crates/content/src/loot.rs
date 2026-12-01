use crate::boss::LootTable;

pub const VANILLA_ITEM_PREFIX: &str = "minecraft:";

pub fn is_vanilla_item(item_id: &str) -> bool {
    if !item_id.starts_with(VANILLA_ITEM_PREFIX) {
        return false;
    }
    let name = &item_id[VANILLA_ITEM_PREFIX.len()..];
    !name.is_empty() && name.chars().all(|c| c.is_ascii_lowercase() || c == '_' || c.is_ascii_digit())
}

pub fn validate_loot_table_vanilla(table: &LootTable) -> Result<(), String> {
    for drop in &table.drops {
        if !is_vanilla_item(&drop.item_id) {
            return Err(format!(
                "non-vanilla item in loot table: '{}'. Only vanilla items ('minecraft:...') allowed.",
                drop.item_id
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::boss::LootDrop;

    #[test]
    fn test_vanilla_item_validation() {
        assert!(is_vanilla_item("minecraft:diamond"));
        assert!(is_vanilla_item("minecraft:nether_star"));
        assert!(!is_vanilla_item("custom_mod:magic_sword"));
        assert!(!is_vanilla_item("diamond"));
    }

    #[test]
    fn test_loot_table_vanilla_check() {
        let valid_table = LootTable {
            rolls: 1,
            drops: vec![
                LootDrop {
                    item_id: "minecraft:diamond".to_string(),
                    min_count: 1,
                    max_count: 2,
                    chance: 1.0,
                },
                LootDrop {
                    item_id: "minecraft:netherite_scrap".to_string(),
                    min_count: 1,
                    max_count: 1,
                    chance: 0.5,
                },
            ],
        };
        assert!(validate_loot_table_vanilla(&valid_table).is_ok());

        let invalid_table = LootTable {
            rolls: 1,
            drops: vec![LootDrop {
                item_id: "mod:dark_matter".to_string(),
                min_count: 1,
                max_count: 1,
                chance: 1.0,
            }],
        };
        assert!(validate_loot_table_vanilla(&invalid_table).is_err());
    }
}
