//! Contact damage and combat timers.
//!
//! Attack skills live in [`crate::skills`]. This module handles non-slot combat:
//! enemy contact damage to players, Sigma-state contact damage to enemies, i-frames,
//! and stun timers.

use crate::entities::{EntityId, EntityStore};
use crate::events::GameEvent;

pub const CONTACT_IFRAMES: f32 = 1.0;
pub const PLAYER_KNOCKBACK: f32 = 200.0;
pub const PLAYER_KNOCKBACK_LIFT: f32 = 220.0;
/// Sigma state contact damage dealt to enemies on touch (star-powerup-like).
pub const SIGMA_CONTACT_DAMAGE: f32 = 9999.0;
/// Base stomp/jump damage: 5 + 1 per Strength point.
pub const STOMP_DAMAGE_BASE: f32 = 5.0;
pub const STOMP_DAMAGE_PER_STRENGTH: f32 = 1.0;
pub const STOMP_BOUNCE_VELOCITY: f32 = 320.0;

/// Handles contact interactions between players and hostiles.
/// - Falling players can stomp jump-vulnerable enemies (Mario-like), dealing damage and bouncing.
/// - Normal players take contact damage from enemies (respecting i-frames).
/// - Players in active Sigma state are immune to contact damage and damage enemies on touch.
pub fn contact_damage(store: &mut EntityStore, events: &mut Vec<GameEvent>) {
    let players: Vec<EntityId> = store.players().map(|entity| entity.id).collect();

    for player_id in players {
        let Some((
            player_rect,
            player_center,
            player_team,
            sigma_active,
            iframes,
            player_vel_y,
            player_strength,
            player_air_time,
        )) = store
            .get(player_id)
            .filter(|player| player.health.is_alive())
            .map(|player| {
                (
                    player.rect(),
                    player.center(),
                    player.team,
                    player.player().is_some_and(|p| p.sigma.is_active()),
                    player.health.iframes,
                    player.body.vel.y,
                    player.attributes.strength,
                    player.locomotion.air_time,
                )
            })
        else {
            continue;
        };

        let hostiles = store.hostiles_in_rect(player_rect, player_team);
        if hostiles.is_empty() {
            continue;
        }

        if sigma_active {
            // Star-powerup-like state: damage enemies on contact, no damage taken.
            for enemy_id in hostiles {
                let Some(enemy) = store.get(enemy_id) else {
                    continue;
                };
                if !enemy.is_enemy() || !enemy.health.is_alive() {
                    continue;
                }
                let direction = if enemy.center().x >= player_center.x {
                    1.0
                } else {
                    -1.0
                };
                let Some(enemy) = store.get_mut(enemy_id) else {
                    continue;
                };
                let applied = enemy.health.damage(SIGMA_CONTACT_DAMAGE);
                if applied <= 0.0 {
                    continue;
                }
                crate::mechanics::apply_impact(
                    &mut enemy.body,
                    &mut enemy.impact,
                    direction,
                    180.0,
                    160.0,
                    0.15,
                );
                events.push(GameEvent::SkillHit {
                    attacker: player_id,
                    target: enemy_id,
                    skill: crate::skills::SkillId::Melee, // contact/state hit
                    damage: applied,
                    combo: 0,
                });
            }
            continue;
        }

        let mut foot_contact = false;
        let falling = player_vel_y > 0.0 && player_air_time >= 0.1;
        // Foot shield: while falling long enough, the lower part of the player's
        // hitbox is protected from enemy contact damage.
        let foot_shield_top = player_rect.y + player_rect.h * 0.45;
        for enemy_id in &hostiles {
            let Some(enemy) = store.get(*enemy_id) else {
                continue;
            };
            if !enemy.is_enemy() || !enemy.health.is_alive() {
                continue;
            }
            let can_stomp = enemy
                .enemy()
                .is_some_and(|data| data.vulnerable_to_jump_damage);
            let enemy_top = enemy.body.pos.y;
            // Contact is in the shielded lower hitbox when falling and the enemy
            // overlaps that lower zone (from-above / feet contact).
            let player_top = player_rect.y;
            let from_above = falling
                && (enemy_top >= foot_shield_top - 4.0
                    || player_top < enemy_top + enemy.body.size.y * 0.55);
            if !from_above {
                continue;
            }

            // Feet contact: immune to enemy contact damage.
            foot_contact = true;
            if !can_stomp {
                break;
            }

            let direction = if player_center.x >= enemy.center().x {
                1.0
            } else {
                -1.0
            };
            let Some(enemy) = store.get_mut(*enemy_id) else {
                continue;
            };
            let stomp_damage =
                STOMP_DAMAGE_BASE + (player_strength as f32) * STOMP_DAMAGE_PER_STRENGTH;
            let applied = enemy.health.damage(stomp_damage);
            if applied > 0.0 {
                crate::mechanics::apply_impact(
                    &mut enemy.body,
                    &mut enemy.impact,
                    direction,
                    80.0,
                    120.0,
                    0.10,
                );
            }
            let _ = applied;
            if let Some(player) = store.get_mut(player_id) {
                let jump_boost = player.skills.jump.held || player.skills.jump.buffer > 0.0;
                let bounce = if jump_boost {
                    STOMP_BOUNCE_VELOCITY + player.stats.jump_speed * 0.45
                } else {
                    STOMP_BOUNCE_VELOCITY
                };
                player.body.vel.y = -bounce;
                player.body.on_ground = false;
            }
            events.push(GameEvent::SkillHit {
                attacker: player_id,
                target: *enemy_id,
                skill: crate::skills::SkillId::Melee,
                damage: applied,
                combo: 0,
            });
            break;
        }
        if foot_contact {
            continue;
        }

        if iframes > 0.0 {
            continue;
        }

        for enemy_id in hostiles {
            let Some(enemy) = store.get(enemy_id) else {
                continue;
            };
            if !enemy.is_enemy() || !enemy.health.is_alive() {
                continue;
            }
            let damage = enemy.enemy().map(|data| data.contact_damage).unwrap_or(0.0);
            let direction = if player_center.x >= enemy.center().x {
                1.0
            } else {
                -1.0
            };

            let applied = store
                .get_mut(player_id)
                .map(|player| {
                    let applied = player.health.damage(damage);
                    player.health.iframes = CONTACT_IFRAMES;
                    crate::mechanics::apply_knockback(
                        &mut player.body,
                        direction,
                        PLAYER_KNOCKBACK,
                        PLAYER_KNOCKBACK_LIFT,
                    );
                    applied
                })
                .unwrap_or(0.0);

            if applied > 0.0 {
                events.push(GameEvent::PlayerDamaged {
                    player: player_id,
                    source: enemy_id,
                    damage: applied,
                });
            }
            break;
        }
    }
}

/// Ticks i-frames and stun. Skill timers are ticked in [`crate::skills::Skills::tick`].
pub fn tick_timers(store: &mut EntityStore, dt: f32) {
    for entity in store.iter_mut() {
        entity.health.tick(dt);
        entity.impact.tick(dt);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{EntityId, EntitySpec};
    use crate::math::Vec2;

    fn setup() -> (EntityStore, EntityId, EntityId) {
        let mut store = EntityStore::new();
        let player = store.spawn(EntitySpec::player(0, Vec2::new(0.0, 0.0)));
        let enemy = store.spawn(EntitySpec::slime(Vec2::new(0.0, 0.0)));
        (store, player, enemy)
    }

    #[test]
    fn stomp_damages_jump_vulnerable_enemy_and_bounces_player() {
        let mut store = EntityStore::new();
        let player = store.spawn(EntitySpec::player(0, Vec2::new(0.0, 0.0)));
        let enemy = store.spawn(EntitySpec::slime(Vec2::new(0.0, 30.0)));
        {
            let p = store.get_mut(player).unwrap();
            p.attributes.strength = 6;
            p.stats = crate::entities::Stats::player(p.attributes);
            p.body.vel.y = 200.0;
            p.body.pos.y = 30.0 - p.body.size.y + 4.0; // near enemy top, falling
            p.locomotion.air_time = 0.2;
        }
        {
            let e = store.get_mut(enemy).unwrap();
            e.stats.max_health = 20.0;
            e.health.current = 20.0;
        }
        let mut events = Vec::new();
        contact_damage(&mut store, &mut events);

        let p = store.get(player).unwrap();
        assert!(p.body.vel.y < 0.0, "player should bounce upward");
        let e = store.get(enemy).unwrap();
        assert_eq!(
            e.health.current, 9.0,
            "enemy should take stomp damage (base 5 + strength)"
        );
    }

    #[test]
    fn contact_damage_respects_iframes() {
        let (mut store, player, _) = setup();
        let mut events = Vec::new();

        contact_damage(&mut store, &mut events);
        assert_eq!(store.get(player).unwrap().health.current, 7.0);
        assert_eq!(store.get(player).unwrap().health.iframes, CONTACT_IFRAMES);
        assert!(events
            .iter()
            .any(|event| matches!(event, GameEvent::PlayerDamaged { .. })));

        contact_damage(&mut store, &mut events);
        assert_eq!(store.get(player).unwrap().health.current, 7.0);

        tick_timers(&mut store, CONTACT_IFRAMES + crate::DT);
        contact_damage(&mut store, &mut events);
        assert_eq!(store.get(player).unwrap().health.current, 4.0);
    }
}
