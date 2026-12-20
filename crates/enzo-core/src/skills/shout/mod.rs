//! Shout: launches a short-range burst of sound-wave projectiles.

use crate::entities::{AttributeId, AttributeSet, EntitySpec, EntityStore, EquipmentTags};
use crate::events::GameEvent;
use crate::math::Vec2;

use super::{
    Activation, EntityType, Requirements, SkillActivation, SkillAssets, SkillCategory, SkillDef,
    SkillId, SkillResult, SkillSource, SkillTiming,
};

pub const COST: f32 = 4.0;
pub const COOLDOWN: f32 = 2.0;
pub const DAMAGE: f32 = 2.0;
pub const WAVE_SIZE: Vec2 = Vec2::new(12.0, 10.0);
pub const WAVE_SPEED: f32 = 320.0;
pub const WAVE_LIFETIME: f32 = 0.45;
pub const ANIM_TIME: f32 = 0.25;

pub const REQUIREMENTS: Requirements = Requirements::new(
    &[EntityType::Playable, EntityType::Enemy],
    1,
    AttributeSet::ZERO.with(AttributeId::SCREAMING, 1),
    EquipmentTags::NONE,
);

pub static DEF: SkillDef = SkillDef {
    id: SkillId::Shout,
    category: SkillCategory::Attack,
    source: SkillSource::Innate,
    activation: Activation::Press,
    requirements: REQUIREMENTS,
    base_skill_level: 0,
    min_skill_level: 1,
    progression: &[1, 2, 3, 4, 5],
    aura_cost: COST,
    cooldown: COOLDOWN,
    timing: SkillTiming::PostPhysics,
    can_use_underwater: false,
    assets: SkillAssets {
        icon: "assets/skills/shout/icon.png",
        entity: None,
        particles: Some("assets/skills/shout/wave.png"),
        cast_sfx: Some("shout"),
    },
};

/// Visual/animation metadata co-located with the skill module.
pub mod visual {
    pub const ICON: &str = "assets/skills/shout/icon.png";
    pub const WAVE: &str = "assets/skills/shout/wave.png";
    pub const ANIM_DURATION: f32 = super::ANIM_TIME;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub anim_timer: f32,
}

impl State {
    pub fn tick(&mut self, dt: f32) {
        self.anim_timer = (self.anim_timer - dt).max(0.0);
    }
}

pub fn activate(
    state: &mut State,
    act: SkillActivation<'_>,
    store: &mut EntityStore,
    events: &mut Vec<GameEvent>,
) -> SkillResult {
    if !act.input.pressed {
        return SkillResult::Idle;
    }
    let (steps, ego) = store
        .get(act.entity_id)
        .map(|entity| {
            let ctx = entity.skill_context();
            (
                SkillId::Shout.tier_steps(ctx).max(0) as f32,
                entity.attributes.ego as f32,
            )
        })
        .unwrap_or((0.0, 0.0));
    let scale = 1.0 + 0.10 * steps;
    let damage = (DAMAGE * scale + ego * 0.35 * (1.0 + 0.2 * steps))
        .round()
        .max(1.0);
    let speed = WAVE_SPEED * (1.0 + 0.05 * steps);
    let lifetime = WAVE_LIFETIME + 0.04 * steps;

    state.anim_timer = ANIM_TIME;

    let facing = if act.facing >= 0 { 1 } else { -1 };
    let base_x = if facing > 0 {
        act.rect.right() + 2.0
    } else {
        act.rect.x - WAVE_SIZE.x - 2.0
    };
    let center_y = act.rect.y + act.rect.h * 0.5;

    // A wide burst of small wave projectiles.
    let offsets: [(f32, f32); 7] = [
        (-18.0, -90.0),
        (-12.0, -55.0),
        (-6.0, -25.0),
        (0.0, 0.0),
        (6.0, 25.0),
        (12.0, 55.0),
        (18.0, 90.0),
    ];
    for (idx, (y_off, vy)) in offsets.into_iter().enumerate() {
        let pos = Vec2::new(base_x, center_y + y_off - WAVE_SIZE.y * 0.5);
        // Only the center wave applies damage/hit feedback.
        let projectile_damage = if idx == 3 { damage } else { 0.0 };
        let projectile = store.spawn(
            EntitySpec::projectile(
                SkillId::Shout,
                act.entity_id,
                pos,
                facing,
                projectile_damage,
                act.team,
                WAVE_SIZE,
                speed,
                lifetime,
            )
            .with_velocity(Vec2::new(facing as f32 * speed, vy)),
        );
        events.push(GameEvent::SkillProjectileSpawned {
            owner: act.entity_id,
            skill: SkillId::Shout,
            projectile,
        });
    }

    events.push(GameEvent::SkillActivated {
        player: act.entity_id,
        slot: act.slot,
        skill: SkillId::Shout,
    });
    SkillResult::Started
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::AttributeId;

    #[test]
    fn shout_requires_one_screaming_point() {
        assert_eq!(DEF.base_skill_level, 0);
        assert_eq!(DEF.min_skill_level, 1);
        assert_eq!(REQUIREMENTS.min_attributes.get(AttributeId::SCREAMING), 1);
    }
}
