pub fn full_strength_damage(attack_damage: f64) -> f32 {
    attack_damage as f32
}

#[cfg(test)]
mod tests {
    use super::full_strength_damage;

    #[test]
    fn rapid_hit_uses_full_attack_damage() {
        assert_eq!(full_strength_damage(7.0), 7.0);
    }

    #[test]
    fn fist_damage_is_one() {
        assert_eq!(full_strength_damage(1.0), 1.0);
    }
}

#[cfg(target_family = "wasm")]
mod plugin {
    use super::full_strength_damage;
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
                let _ = event.update(|hit| hit.damage = full_strength_damage(base));
                return;
            }
        }
    }

    register_plugin!(CombatPlugin);
}
