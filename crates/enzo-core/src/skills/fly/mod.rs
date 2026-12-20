//! Controlled flight. Disables gravity while the skill is active.

use crate::entities::{AttributeSet, Body, EquipmentTags};
use crate::math::approach;
use crate::physics;

use super::{
    Activation, EntityType, Requirements, SkillAssets, SkillCategory, SkillDef, SkillId,
    SkillSource, SkillTiming,
};

pub const FLY_SPEED: f32 = 180.0;
pub const FLY_ACCEL: f32 = 900.0;
/// Aura consumed while flying.
pub const AURA_PER_SECOND: f32 = 2.0;

pub const REQUIREMENTS: Requirements = Requirements::new(
    &[EntityType::Playable, EntityType::Enemy],
    1,
    AttributeSet::ZERO,
    EquipmentTags::NONE,
);

pub static DEF: SkillDef = SkillDef {
    id: SkillId::Fly,
    category: SkillCategory::Movement,
    source: SkillSource::Equipment,
    activation: Activation::Press,
    requirements: REQUIREMENTS,
    base_skill_level: 0,
    min_skill_level: 1,
    progression: &[1, 2, 3, 4, 5],
    aura_cost: 0.0,
    cooldown: 0.0,
    timing: SkillTiming::PrePhysics,
    can_use_underwater: true,
    assets: SkillAssets {
        icon: "assets/skills/fly/icon.png",
        entity: None,
        particles: Some("assets/skills/fly/aura.png"),
        cast_sfx: None,
    },
};

/// Visual/animation metadata co-located with the skill module.
pub mod visual {
    pub const ICON: &str = "assets/skills/fly/icon.png";
    pub const AURA: &str = "assets/skills/fly/aura.png";
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub horizontal_intent: i8,
    pub vertical_intent: i8,
    /// True while the fly button is held and flight is allowed.
    pub active: bool,
}

impl State {
    pub fn update(&mut self, body: &mut Body, dt: f32) {
        let target_x = self.horizontal_intent as f32 * FLY_SPEED;
        let target_y = self.vertical_intent as f32 * FLY_SPEED;
        body.vel.x = approach(body.vel.x, target_x, FLY_ACCEL * dt);
        body.vel.y = approach(body.vel.y, target_y, FLY_ACCEL * dt);
        if self.horizontal_intent != 0 {
            body.facing = self.horizontal_intent;
        }
        if self.horizontal_intent == 0 && body.vel.x.abs() < 5.0 {
            body.vel.x = 0.0;
        }
        if self.vertical_intent == 0 && body.vel.y.abs() < 5.0 {
            body.vel.y = 0.0;
        }
        body.on_ground = false;
        let _ = physics::GRAVITY; // referência explícita ao contrato antigo
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec2;

    #[test]
    fn fly_moves_vertically() {
        let mut state = State {
            horizontal_intent: 0,
            vertical_intent: -1,
            active: true,
        };
        let mut body = Body::new(Vec2::ZERO, crate::entities::ENZO_SIZE);
        for _ in 0..30 {
            state.update(&mut body, 1.0 / 60.0);
        }
        assert!(body.vel.y < 0.0);
    }
}
