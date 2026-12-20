//! Enzotella Shot: equipment-granted projectile placeholder.

use crate::entities::{AttributeSet, EntitySpec, EntityStore, EquipmentTags};
use crate::events::GameEvent;
use crate::math::Vec2;

use super::{
    Activation, EntityType, Requirements, SkillActivation, SkillAssets, SkillCategory, SkillDef,
    SkillId, SkillResult, SkillSource, SkillTiming,
};

pub const COST: f32 = 2.0;
pub const COOLDOWN: f32 = 0.25;
pub const SIZE: Vec2 = Vec2::new(16.0, 10.0);
pub const SPEED: f32 = 520.0;
pub const LIFETIME: f32 = 4.4;
pub const DAMAGE: f32 = 2.0;

pub const REQUIREMENTS: Requirements = Requirements {
    entity_types: &[EntityType::Playable, EntityType::Enemy],
    min_level: 1,
    min_skill_level: 1,
    min_attributes: AttributeSet::ZERO,
    required_equipment: EquipmentTags::ENZOTELLA_GUN,
};

pub static DEF: SkillDef = SkillDef {
    id: SkillId::EnzotellaShot,
    category: SkillCategory::Attack,
    source: SkillSource::Equipment,
    activation: Activation::Press,
    requirements: REQUIREMENTS,
    base_skill_level: 0,
    min_skill_level: 1,
    progression: &[1, 2, 3],
    aura_cost: COST,
    cooldown: COOLDOWN,
    timing: SkillTiming::PostPhysics,
    can_use_underwater: true,
    assets: SkillAssets {
        icon: "assets/skills/enzotella_shot/icon.png",
        entity: Some("assets/skills/enzotella_shot/projectile.png"),
        particles: Some("assets/skills/enzotella_shot/splash.png"),
        cast_sfx: Some("nutella_shot"),
    },
};

/// Visual/animation metadata co-located with the skill module.
pub mod visual {
    pub const ICON: &str = "assets/skills/enzotella_shot/icon.png";
    pub const PROJECTILE: &str = "assets/skills/enzotella_shot/projectile.png";
    pub const SPLASH: &str = "assets/skills/enzotella_shot/splash.png";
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
    let (_steps, ego) = store
        .get(act.entity_id)
        .map(|entity| {
            let ctx = entity.skill_context();
            (
                SkillId::EnzotellaShot.tier_steps(ctx).max(0) as f32,
                entity.attributes.ego as f32,
            )
        })
        .unwrap_or((0.0, 0.0));
    let damage = (DAMAGE + (ego / 2.0).floor()).max(1.0);
    let speed = SPEED;
    let lifetime = LIFETIME;

    let facing = if act.facing >= 0 { 1 } else { -1 };
    let pos = Vec2::new(
        if facing > 0 {
            act.rect.right() + 2.0
        } else {
            act.rect.x - SIZE.x - 2.0
        },
        act.rect.y + (act.rect.h - SIZE.y) * 0.5,
    );
    let projectile = store.spawn(EntitySpec::projectile(
        SkillId::EnzotellaShot,
        act.entity_id,
        pos,
        facing,
        damage,
        act.team,
        SIZE,
        speed,
        lifetime,
    ));

    // Use the same punch animation while shooting so the gun overlay follows the arm.
    if let Some(entity) = store.get_mut(act.entity_id) {
        let punch = &mut entity.skills.punch;
        punch.variant = ((act.tick as u32)
            .wrapping_mul(1664525)
            .wrapping_add(act.entity_id.0)
            .wrapping_mul(1013904223)
            % super::punch::PUNCH_VARIANTS as u32
            + 1) as u8;
        punch.anim_timer = super::punch::PUNCH_ANIM_TIME;
    }

    events.push(GameEvent::SkillProjectileSpawned {
        owner: act.entity_id,
        skill: SkillId::EnzotellaShot,
        projectile,
    });
    events.push(GameEvent::SkillActivated {
        player: act.entity_id,
        slot: act.slot,
        skill: SkillId::EnzotellaShot,
    });
    SkillResult::Started
}
