//! Mogging: an aura-consuming projectile that pierces enemies.

use crate::entities::{AttributeSet, EntityId, EntitySpec, EntityStore, EquipmentTags};
use crate::events::GameEvent;
use crate::map::Level;
use crate::math::{Rect, Vec2};

use super::{
    Activation, EntityType, Requirements, SkillActivation, SkillAssets, SkillCategory, SkillDef,
    SkillId, SkillResult, SkillSource, SkillTiming,
};

pub const MOGGING_COST: f32 = 3.0;
pub const MOGGING_COOLDOWN: f32 = 0.35;
pub const MOGGING_SIZE: Vec2 = Vec2::new(24.0, 12.0);
pub const MOGGING_SPEED: f32 = 620.0;
pub const MOGGING_LIFETIME: f32 = 1.4;
pub const MOGGING_RANGE: f32 = 480.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TierParams {
    pub projectiles: u8,
    pub damage_bonus_ego: f32,
    pub speed: f32,
    pub lifetime: f32,
    pub aura_cost: f32,
    pub cooldown: f32,
}

pub fn tier_params(tier: u8) -> TierParams {
    match tier {
        0 | 1 => TierParams {
            projectiles: 1,
            damage_bonus_ego: 0.0,
            speed: MOGGING_SPEED,
            lifetime: MOGGING_LIFETIME * 2.0,
            aura_cost: 3.0,
            cooldown: 0.35,
        },
        3 => TierParams {
            projectiles: 1,
            damage_bonus_ego: 1.0,
            speed: 680.0,
            lifetime: 3.4,
            aura_cost: 3.0,
            cooldown: 0.30,
        },
        _ => TierParams {
            // tier 5+
            projectiles: 3,
            damage_bonus_ego: 2.0,
            speed: 700.0,
            lifetime: 3.6,
            aura_cost: 3.0,
            cooldown: 0.35,
        },
    }
}

pub const REQUIREMENTS: Requirements = Requirements {
    entity_types: &[EntityType::Playable, EntityType::Enemy],
    min_level: 1,
    min_skill_level: 1,
    min_attributes: AttributeSet::ZERO,
    required_equipment: EquipmentTags::NONE,
};

pub static DEF: SkillDef = SkillDef {
    id: SkillId::Mogging,
    category: SkillCategory::Attack,
    source: SkillSource::Innate,
    activation: Activation::Press,
    requirements: REQUIREMENTS,
    base_skill_level: 0,
    min_skill_level: 1,
    progression: &[1, 3, 5],
    aura_cost: MOGGING_COST,
    cooldown: MOGGING_COOLDOWN,
    timing: SkillTiming::PostPhysics,
    can_use_underwater: true,
    assets: SkillAssets {
        icon: "assets/skills/mogging/icon.png",
        entity: Some("assets/skills/mogging/projectile.png"),
        particles: Some("assets/skills/mogging/impact.png"),
        cast_sfx: Some("mogging"),
    },
};

/// Visual/animation metadata co-located with the skill module.
pub mod visual {
    pub const ICON: &str = "assets/skills/mogging/icon.png";
    pub const PROJECTILE: &str = "assets/skills/mogging/projectile.png";
    pub const IMPACT: &str = "assets/skills/mogging/impact.png";
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State;

impl State {
    pub fn tick(&mut self, _dt: f32) {}
}

pub fn activate(
    _state: &mut State,
    act: SkillActivation<'_>,
    store: &mut EntityStore,
    events: &mut Vec<GameEvent>,
) -> SkillResult {
    if !act.input.pressed {
        return SkillResult::Idle;
    }

    let (tier, ego) = store
        .get(act.entity_id)
        .map(|entity| {
            let ctx = entity.skill_context();
            let tier = SkillId::Mogging.active_tier(ctx).unwrap_or(1);
            let ego = entity.attributes.ego as f32;
            (tier, ego)
        })
        .unwrap_or((1, 0.0));
    let params = tier_params(tier);
    let damage = (3.0 + (ego / 3.0).floor()).max(1.0);

    let facing = if act.facing >= 0 { 1 } else { -1 };
    let base_x = if facing > 0 {
        act.rect.right() + 4.0
    } else {
        act.rect.x - MOGGING_SIZE.x - 4.0
    };
    let base_y = act.rect.y + (act.rect.h - MOGGING_SIZE.y) * 0.5;

    let spreads: Vec<f32> = match params.projectiles {
        3 => vec![-120.0, 0.0, 120.0],
        _ => vec![0.0],
    };
    for vy in spreads {
        let projectile = store.spawn(
            EntitySpec::projectile_with_range(
                SkillId::Mogging,
                act.entity_id,
                Vec2::new(base_x, base_y),
                facing,
                damage,
                act.team,
                MOGGING_SIZE,
                params.speed,
                params.lifetime,
                MOGGING_RANGE,
            )
            .with_velocity(Vec2::new(facing as f32 * params.speed, vy)),
        );
        events.push(GameEvent::SkillProjectileSpawned {
            owner: act.entity_id,
            skill: SkillId::Mogging,
            projectile,
        });
    }
    events.push(GameEvent::SkillActivated {
        player: act.entity_id,
        slot: act.slot,
        skill: SkillId::Mogging,
    });
    SkillResult::Started
}

/// Move skill projectiles, apply damage, and remove expired/collided ones.
///
/// Solid blocks consume projectiles. Destructible solids take 1 block-damage hit
/// and emit block events; the projectile is consumed on impact.
pub fn update_projectiles(
    store: &mut EntityStore,
    level: &mut Level,
    dt: f32,
    events: &mut Vec<GameEvent>,
) {
    let ids: Vec<EntityId> = store
        .iter()
        .filter(|entity| entity.is_projectile())
        .map(|entity| entity.id)
        .collect();

    for id in ids {
        let Some(entity) = store.get(id) else {
            continue;
        };
        let Some(data) = entity.projectile() else {
            continue;
        };
        let owner = data.owner;
        let skill = data.skill;
        let damage = data.damage;
        let hits = data.hits.clone();
        let lifetime = data.lifetime;
        let team = entity.team;
        let pos = entity.body.pos;
        let mut vel = entity.body.vel;
        let size = entity.body.size;

        if skill == SkillId::EnzotellaShot {
            // Gentle fall so the shot arcs slightly before hitting the ground.
            vel.y = (vel.y + 220.0 * dt).min(crate::physics::MAX_FALL_SPEED);
        }

        let new_pos = pos + vel * dt;
        let rect = Rect::new(new_pos.x, new_pos.y, size.x, size.y);

        if level.rect_overlaps_solid(rect) {
            // Apply one damage hit to destructible blocks in the impact area.
            level.damage_solid_blocks_in_rect(rect, 1, events);
            store.despawn(id);
            events.push(GameEvent::SkillProjectileBlocked { owner, skill });
            continue;
        }

        let traveled = ((new_pos.x - pos.x) * (new_pos.x - pos.x)
            + (new_pos.y - pos.y) * (new_pos.y - pos.y))
            .sqrt();
        if let Some(entity) = store.get_mut(id) {
            entity.body.pos = new_pos;
            entity.body.vel = vel;
            if let Some(data) = entity.projectile_mut() {
                data.lifetime = lifetime - dt;
                data.remaining_range -= traveled;
            }
        }

        let targets: Vec<EntityId> = store
            .hostiles_in_rect(rect, team)
            .into_iter()
            .filter(|target| *target != id)
            .filter(|target| store.get(*target).is_some_and(|entity| entity.is_actor()))
            .filter(|target| !hits.contains(target))
            .collect();

        let mut despawn_after_hit = false;
        for target_id in targets {
            let immune = store
                .get(target_id)
                .is_some_and(|target| target.player().is_some_and(|p| p.sigma.is_active()));
            if immune {
                if let Some(data) = store.get_mut(id).and_then(|entity| entity.projectile_mut()) {
                    data.hits.push(target_id);
                }
                continue;
            }
            let applied = store
                .get_mut(target_id)
                .map(|target| target.health.damage(damage))
                .unwrap_or(0.0);
            if applied <= 0.0 {
                if damage <= 0.0 {
                    if let Some(data) = store.get_mut(id).and_then(|entity| entity.projectile_mut())
                    {
                        data.hits.push(target_id);
                    }
                }
                continue;
            }
            if let Some(data) = store.get_mut(id).and_then(|entity| entity.projectile_mut()) {
                data.hits.push(target_id);
            }
            events.push(GameEvent::SkillHit {
                attacker: owner,
                target: target_id,
                skill,
                damage: applied,
                combo: 0,
            });
            // Enzotella shot is a single-target projectile: it vanishes on first hit.
            if skill == SkillId::EnzotellaShot {
                despawn_after_hit = true;
                break;
            }
        }

        if despawn_after_hit {
            store.despawn(id);
            continue;
        }

        let expired = store
            .get(id)
            .and_then(|entity| entity.projectile())
            .is_some_and(|data| data.lifetime <= 0.0 || data.remaining_range <= 0.0);
        if expired {
            store.despawn(id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::{EntitySpec, EntityStore, TeamId};
    use crate::events::GameEvent;
    use crate::map::Level;
    use crate::math::Vec2;

    fn level() -> Level {
        Level::parse(
            r#"
name: test
world: 1
background: 1
music: 1

[legend]
. = block:empty
# = block:ground
P = marker:player

[map]
P...................
....................
....................
####################
"#,
        )
        .unwrap()
    }

    #[test]
    fn mogging_projectile_despawns_after_range_limit() {
        let mut store = EntityStore::new();
        let owner = store.spawn(EntitySpec::player(0, Vec2::new(0.0, 0.0)));
        let id = store.spawn(EntitySpec::projectile_with_range(
            SkillId::Mogging,
            owner,
            Vec2::new(0.0, 10.0),
            1,
            10.0,
            TeamId::PLAYERS,
            MOGGING_SIZE,
            100.0,
            10.0,
            50.0,
        ));
        let mut level = level();
        let mut events = Vec::new();
        // Move 0.5s at 100px/s = 50px, should hit range limit.
        update_projectiles(&mut store, &mut level, 0.5, &mut events);
        assert!(
            store.get(id).is_none(),
            "projectile should despawn at range limit"
        );
    }

    #[test]
    fn enzotella_shot_vanishes_after_first_enemy_hit() {
        let mut store = EntityStore::new();
        let owner = store.spawn(EntitySpec::player(0, Vec2::new(0.0, 100.0)));
        let enemy1 = store.spawn(EntitySpec::slime(Vec2::new(20.0, 10.0)));
        let enemy2 = store.spawn(EntitySpec::slime(Vec2::new(30.0, 10.0)));
        let id = store.spawn(EntitySpec::projectile(
            SkillId::EnzotellaShot,
            owner,
            Vec2::new(10.0, 10.0),
            1,
            10.0,
            TeamId::PLAYERS,
            Vec2::new(16.0, 10.0),
            100.0,
            10.0,
        ));
        let mut level = level();
        let mut events = Vec::new();
        update_projectiles(&mut store, &mut level, 0.2, &mut events); // moves 20px into enemies
        assert!(
            store.get(id).is_none(),
            "enzotella shot should vanish after first hit"
        );
        let e1 = store.get(enemy1).unwrap();
        let e2 = store.get(enemy2).unwrap();
        let damaged_count = [e1, e2]
            .iter()
            .filter(|e| e.health.current < e.stats.max_health)
            .count();
        assert_eq!(damaged_count, 1, "only one enemy should be damaged");
        assert_eq!(
            events
                .iter()
                .filter(|e| matches!(e, GameEvent::SkillHit { .. }))
                .count(),
            1
        );
    }

    #[test]
    fn mogging_projectile_can_still_pierce_multiple_enemies() {
        let mut store = EntityStore::new();
        let owner = store.spawn(EntitySpec::player(0, Vec2::new(0.0, 100.0)));
        let enemy1 = store.spawn(EntitySpec::slime(Vec2::new(20.0, 10.0)));
        let enemy2 = store.spawn(EntitySpec::slime(Vec2::new(30.0, 10.0)));
        let id = store.spawn(EntitySpec::projectile_with_range(
            SkillId::Mogging,
            owner,
            Vec2::new(10.0, 10.0),
            1,
            10.0,
            TeamId::PLAYERS,
            MOGGING_SIZE,
            100.0,
            10.0,
            500.0,
        ));
        let mut level = level();
        let mut events = Vec::new();
        update_projectiles(&mut store, &mut level, 0.3, &mut events); // moves 30px through both
        assert!(
            store.get(id).is_some(),
            "mogging should pierce and keep flying"
        );
        let e1 = store.get(enemy1).unwrap();
        let e2 = store.get(enemy2).unwrap();
        assert!(e1.health.current < e1.stats.max_health);
        assert!(e2.health.current < e2.stats.max_health);
    }
}
