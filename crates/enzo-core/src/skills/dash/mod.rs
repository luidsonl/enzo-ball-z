//! Short horizontal dash with cooldown.

use crate::entities::{AttributeSet, Body, EquipmentTags};

use super::{
    Activation, EntityType, Requirements, SkillAssets, SkillCategory, SkillDef, SkillId,
    SkillSource, SkillTiming,
};

pub const DASH_SPEED: f32 = 520.0;
pub const DASH_DURATION: f32 = 0.14;
pub const DASH_COOLDOWN: f32 = 0.70;

pub const REQUIREMENTS: Requirements = Requirements::new(
    &[EntityType::Playable],
    1,
    AttributeSet::ZERO,
    EquipmentTags::NONE,
);

pub static DEF: SkillDef = SkillDef {
    id: SkillId::Dash,
    category: SkillCategory::Movement,
    source: SkillSource::Innate,
    activation: Activation::Press,
    requirements: REQUIREMENTS,
    base_skill_level: 0,
    min_skill_level: 1,
    progression: &[1, 2, 3, 4, 5],
    aura_cost: 0.0,
    cooldown: DASH_COOLDOWN,
    timing: SkillTiming::PrePhysics,
    can_use_underwater: false,
    assets: SkillAssets {
        icon: "assets/skills/dash/icon.png",
        entity: None,
        particles: Some("assets/skills/dash/trail.png"),
        cast_sfx: Some("dash"),
    },
};

/// Visual/animation metadata co-located with the skill module.
pub mod visual {
    pub const ICON: &str = "assets/skills/dash/icon.png";
    pub const TRAIL: &str = "assets/skills/dash/trail.png";
    pub const TRAIL_DURATION: f32 = super::DASH_DURATION;
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct State {
    pub active: f32,
    pub pending: bool,
    pub direction: i8,
    pub intent_x: i8,
    pub just_activated: bool,
}

impl State {
    pub fn request(&mut self, facing: i8) {
        self.pending = true;
        self.direction = if facing >= 0 { 1 } else { -1 };
    }

    pub fn tick(&mut self, dt: f32) {
        self.active = (self.active - dt).max(0.0);
    }

    pub fn tick_timers(&mut self, _dt: f32) {}

    /// Tenta iniciar o dash. O cooldown central fica em `Skills.cooldowns`.
    pub fn try_start(&mut self, body: &Body, intent_x: i8) -> bool {
        self.just_activated = false;
        if !self.pending || self.active > 0.0 {
            self.pending = false;
            return false;
        }
        self.pending = false;
        self.direction = if intent_x != 0 {
            intent_x.signum()
        } else if body.facing != 0 {
            body.facing.signum()
        } else {
            1
        };
        self.active = DASH_DURATION;
        self.just_activated = true;
        true
    }

    pub fn is_active(&self) -> bool {
        self.active > 0.0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::math::Vec2;

    #[test]
    fn dash_starts_and_expires() {
        let mut state = State::default();
        let mut body = Body::new(Vec2::ZERO, crate::entities::ENZO_SIZE);
        body.facing = 1;
        state.request(1);
        assert!(state.try_start(&body, 1));
        assert!(state.is_active());
        state.tick(DASH_DURATION);
        assert!(!state.is_active());
    }
}
