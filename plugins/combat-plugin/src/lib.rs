const BAR_SEGMENTS: usize = 10;

pub fn health_bar(current: f32, max: f32) -> String {
    let max = max.max(0.0);
    let current = current.clamp(0.0, max);
    let filled = if max == 0.0 {
        0
    } else {
        ((current / max) * BAR_SEGMENTS as f32).ceil() as usize
    };
    format!(
        "{}{} {}/{}",
        "■".repeat(filled),
        "□".repeat(BAR_SEGMENTS - filled),
        one_decimal(current),
        one_decimal(max)
    )
}

pub fn damage_text(damage: f32) -> String {
    format!("-{}", one_decimal(damage.max(0.0)))
}

fn one_decimal(value: f32) -> String {
    let rounded = (value * 10.0).round() / 10.0;
    if rounded.fract() == 0.0 {
        format!("{rounded:.0}")
    } else {
        format!("{rounded:.1}")
    }
}

pub fn victim_bonus(level: u32, in_tag: bool) -> f64 {
    if level == 0 || !in_tag {
        return 0.0;
    }
    2.5 * f64::from(level)
}

pub fn entity_name(debug_name: &str) -> String {
    let mut name = String::new();
    for (index, character) in debug_name.chars().enumerate() {
        if character.is_ascii_uppercase() {
            if index > 0 {
                name.push('_');
            }
            name.push(character.to_ascii_lowercase());
        } else {
            name.push(character);
        }
    }
    name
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
    use super::{damage_text, entity_name, health_bar, melee_damage, victim_bonus};

    #[test]
    fn health_bar_is_full_at_max_health() {
        assert_eq!(health_bar(20.0, 20.0), "■■■■■■■■■■ 20/20");
    }

    #[test]
    fn health_bar_is_half_at_half_health() {
        assert_eq!(health_bar(10.0, 20.0), "■■■■■□□□□□ 10/20");
    }

    #[test]
    fn health_bar_is_empty_at_zero_health() {
        assert_eq!(health_bar(0.0, 20.0), "□□□□□□□□□□ 0/20");
    }

    #[test]
    fn health_bar_shows_a_segment_for_any_health_left() {
        assert_eq!(health_bar(0.5, 20.0), "■□□□□□□□□□ 0.5/20");
    }

    #[test]
    fn health_bar_clamps_health_outside_its_range() {
        assert_eq!(health_bar(25.0, 20.0), "■■■■■■■■■■ 20/20");
        assert_eq!(health_bar(-3.0, 20.0), "□□□□□□□□□□ 0/20");
    }

    #[test]
    fn health_bar_is_empty_without_max_health() {
        assert_eq!(health_bar(5.0, 0.0), "□□□□□□□□□□ 0/0");
    }

    #[test]
    fn damage_text_drops_a_whole_decimal() {
        assert_eq!(damage_text(7.0), "-7");
    }

    #[test]
    fn damage_text_rounds_to_one_decimal() {
        assert_eq!(damage_text(7.46), "-7.5");
    }

    #[test]
    fn damage_text_is_zero_for_negative_damage() {
        assert_eq!(damage_text(-2.0), "-0");
    }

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
    use super::{damage_text, entity_name, health_bar, melee_damage, victim_bonus};
    use pumpkin_plugin_api_v0_2::{
        Attribute, BillboardMode, Context, EntityDisplayExt, EntityType, Plugin, PluginMetadata,
        Result, Server, TextComponent, TextDisplayEntityExt,
        enchantments_wit::Enchantment,
        events::{EntityDamageByEntityEvent, EventHandler, EventPriority, EventRef},
        register_plugin, scheduler,
        uuid::Uuid,
        wit::pumpkin::plugin::status_effect::StatusEffectType,
        world as world_api,
    };

    const DAMAGE_NUMBER_TICKS: u64 = 20;
    const DAMAGE_NUMBER_HEIGHT: f64 = 2.0;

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
                let enchantments = match server.get_player_by_uuid(attacker.get_uuid()) {
                    Some(player) => match player.get_inventory().get_main_hand() {
                        Some(stack) => stack.get_enchantments().await,
                        None => Vec::new(),
                    },
                    None => Vec::new(),
                };
                let level_of = |wanted: Enchantment| {
                    enchantments
                        .iter()
                        .find(|value| value.enchantment == wanted)
                        .map_or(0, |value| value.level)
                };
                let victim_name = world
                    .get_entity_by_id(data.entity_id)
                    .map(|victim| entity_name(&format!("{:?}", victim.get_type())))
                    .unwrap_or_default();
                let in_tag = |tag: &str| world_api::is_entity_type_in_tag(&victim_name, tag);
                let victim_total = victim_bonus(
                    level_of(Enchantment::Smite),
                    in_tag("#minecraft:sensitive_to_smite"),
                ) + victim_bonus(
                    level_of(Enchantment::BaneOfArthropods),
                    in_tag("#minecraft:sensitive_to_bane_of_arthropods"),
                ) + victim_bonus(
                    level_of(Enchantment::Impaling),
                    in_tag("#minecraft:sensitive_to_impaling"),
                );
                let strength_amplifier = living
                    .get_effect(StatusEffectType::Strength)
                    .map(|effect| effect.amplifier);
                if let Some(damage) = melee_damage(
                    &data.cause,
                    base + victim_total,
                    level_of(Enchantment::Sharpness),
                    strength_amplifier,
                ) {
                    let _ = event.update(|hit| hit.damage = damage);
                }
                let victim_id = data.entity_id;
                let attacker_uuid = attacker.get_uuid();
                let health_before = world
                    .get_entity_by_id(victim_id)
                    .and_then(|victim| victim.as_living())
                    .map(|victim| victim.get_health());
                if let Some(before) = health_before {
                    scheduler::schedule_delayed_task(1, move |server| async move {
                        show_hit(server, victim_id, attacker_uuid, before).await;
                    });
                }
                return;
            }
        }
    }

    /// Runs one tick after the hit so it reads the health left after armor and other reductions.
    async fn show_hit(server: Server, victim_id: i32, attacker_uuid: Uuid, before: f32) {
        for world in server.get_all_worlds() {
            let Some(victim) = world.get_entity_by_id(victim_id) else {
                continue;
            };
            let Some(living) = victim.as_living() else {
                return;
            };
            let current = living.get_health();
            if let Some(player) = server.get_player_by_uuid(attacker_uuid) {
                player.show_actionbar(TextComponent::text(&health_bar(
                    current,
                    living.get_max_health(),
                )));
            }
            let dealt = before - current;
            if dealt <= 0.0 {
                return;
            }
            let (x, y, z) = victim.get_position();
            let number = world
                .spawn_entity(EntityType::TextDisplay, (x, y + DAMAGE_NUMBER_HEIGHT, z))
                .await;
            if let Some(text) = number.as_text_display() {
                text.set_plain_text(&damage_text(dealt));
                text.get_display().set_billboard(BillboardMode::Center);
            }
            let Ok(number_id) = i32::try_from(number.get_id()) else {
                number.remove();
                return;
            };
            scheduler::schedule_delayed_task(DAMAGE_NUMBER_TICKS, move |server| async move {
                remove_entity(&server, number_id);
            });
            return;
        }
    }

    fn remove_entity(server: &Server, entity_id: i32) {
        for world in server.get_all_worlds() {
            if let Some(entity) = world.get_entity_by_id(entity_id) {
                entity.remove();
                return;
            }
        }
    }

    register_plugin!(CombatPlugin);
}
