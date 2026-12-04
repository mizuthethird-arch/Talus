pub fn victim_bonus(_level: u32, _in_tag: bool) -> f64 {
    0.0
}

pub fn entity_name(_debug_name: &str) -> String {
    String::new()
}

pub fn melee_damage(
    cause: &str,
    attack_damage: f64,
    sharpness_level: u32,
    strength_amplifier: Option<u8>,
) -> Option<f32> {
    let name = cause.strip_prefix("minecraft:").unwrap_or(cause);
    if name != "player_attack" {
        return None;
    }
    let sharpness = if sharpness_level == 0 {
        0.0
    } else {
        1.0 + 0.5 * f64::from(sharpness_level - 1)
    };
    let strength = strength_amplifier.map_or(0.0, |amplifier| 3.0 * (f64::from(amplifier) + 1.0));
    Some((attack_damage + sharpness + strength) as f32)
}

#[cfg(test)]
mod tests {
    use super::{entity_name, melee_damage, victim_bonus};

    #[test]
    fn smite_level_two_adds_five_against_tagged_victim() {
        assert_eq!(victim_bonus(2, true), 5.0);
    }

    #[test]
    fn victim_bonus_is_zero_against_untagged_victim() {
        assert_eq!(victim_bonus(2, false), 0.0);
    }

    #[test]
    fn victim_bonus_is_zero_without_enchantment() {
        assert_eq!(victim_bonus(0, true), 0.0);
    }

    #[test]
    fn entity_name_is_snake_case() {
        assert_eq!(entity_name("WitherSkeleton"), "wither_skeleton");
        assert_eq!(entity_name("Skeleton"), "skeleton");
    }

    #[test]
    fn player_attack_uses_full_attack_damage() {
        assert_eq!(melee_damage("player_attack", 7.0, 0, None), Some(7.0));
    }

    #[test]
    fn namespaced_player_attack_uses_full_attack_damage() {
        assert_eq!(
            melee_damage("minecraft:player_attack", 7.0, 0, None),
            Some(7.0)
        );
    }

    #[test]
    fn fist_player_attack_is_one() {
        assert_eq!(melee_damage("player_attack", 1.0, 0, None), Some(1.0));
    }

    #[test]
    fn sharpness_adds_half_heart_per_level_above_first() {
        assert_eq!(melee_damage("player_attack", 7.0, 3, None), Some(9.0));
    }

    #[test]
    fn strength_adds_three_per_amplifier_level() {
        assert_eq!(melee_damage("player_attack", 7.0, 0, Some(1)), Some(13.0));
    }

    #[test]
    fn other_causes_are_left_unchanged() {
        assert_eq!(melee_damage("thorns", 7.0, 3, Some(1)), None);
        assert_eq!(melee_damage("minecraft:thorns", 7.0, 3, Some(1)), None);
    }
}

#[cfg(target_family = "wasm")]
mod plugin {
    use super::melee_damage;
    use pumpkin_plugin_api_v0_2::{
        Attribute, Context, EntityType, Plugin, PluginMetadata, Result, Server,
        enchantments_wit::Enchantment,
        events::{EntityDamageByEntityEvent, EventHandler, EventPriority, EventRef},
        register_plugin,
        wit::pumpkin::plugin::status_effect::StatusEffectType,
    };

    struct CombatPlugin;

    impl Plugin for CombatPlugin {
        fn new() -> Self {
            Self
        }

        fn metadata(&self) -> PluginMetadata {
            PluginMetadata {
                name: "combat-plugin".into(),
                version: "0.1.0".into(),
                authors: Vec::new(),
                description: "Pre-1.9 full-strength player attacks".into(),
                dependencies: Vec::new(),
                permissions: Vec::new(),
            }
        }

        async fn on_load(&self, context: Context) -> Result<()> {
            context.register_event_handler::<EntityDamageByEntityEvent, _>(
                FullStrengthHit,
                EventPriority::Normal,
                false,
            );
            Ok(())
        }
    }

    struct FullStrengthHit;

    impl EventHandler<EntityDamageByEntityEvent> for FullStrengthHit {
        async fn handle(&self, server: Server, event: EventRef<'_, EntityDamageByEntityEvent>) {
            let Ok(data) = event.get() else { return };
            if data.cancelled {
                return;
            }
            for world in server.get_all_worlds() {
                let Some(attacker) = world.get_entity_by_id(data.damager_id) else {
                    continue;
                };
                if attacker.get_type() != EntityType::Player {
                    return;
                }
                let Some(living) = attacker.as_living() else {
                    return;
                };
                let base = living.get_attribute_value(Attribute::AttackDamage);
                let sharpness_level = match server.get_player_by_uuid(attacker.get_uuid()) {
                    Some(player) => match player.get_inventory().get_main_hand() {
                        Some(stack) => stack
                            .get_enchantments()
                            .await
                            .iter()
                            .find(|value| value.enchantment == Enchantment::Sharpness)
                            .map_or(0, |value| value.level),
                        None => 0,
                    },
                    None => 0,
                };
                let strength_amplifier = living
                    .get_effect(StatusEffectType::Strength)
                    .map(|effect| effect.amplifier);
                if let Some(damage) =
                    melee_damage(&data.cause, base, sharpness_level, strength_amplifier)
                {
                    let _ = event.update(|hit| hit.damage = damage);
                }
                return;
            }
        }
    }

    register_plugin!(CombatPlugin);
}
