pub fn melee_damage(cause: &str, attack_damage: f64) -> Option<f32> {
    let name = cause.strip_prefix("minecraft:").unwrap_or(cause);
    (name == "player_attack").then_some(attack_damage as f32)
}

#[cfg(test)]
mod tests {
    use super::melee_damage;

    #[test]
    fn player_attack_uses_full_attack_damage() {
        assert_eq!(melee_damage("player_attack", 7.0), Some(7.0));
    }

    #[test]
    fn namespaced_player_attack_uses_full_attack_damage() {
        assert_eq!(melee_damage("minecraft:player_attack", 7.0), Some(7.0));
    }

    #[test]
    fn fist_player_attack_is_one() {
        assert_eq!(melee_damage("player_attack", 1.0), Some(1.0));
    }

    #[test]
    fn other_causes_are_left_unchanged() {
        assert_eq!(melee_damage("thorns", 7.0), None);
        assert_eq!(melee_damage("minecraft:thorns", 7.0), None);
    }
}

#[cfg(target_family = "wasm")]
mod plugin {
    use super::melee_damage;
    use pumpkin_plugin_api_v0_2::{
        Attribute, Context, EntityType, Plugin, PluginMetadata, Result, Server,
        events::{EntityDamageByEntityEvent, EventHandler, EventPriority, EventRef},
        register_plugin,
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
                if let Some(damage) = melee_damage(&data.cause, base) {
                    let _ = event.update(|hit| hit.damage = damage);
                }
                return;
            }
        }
    }

    register_plugin!(CombatPlugin);
}
