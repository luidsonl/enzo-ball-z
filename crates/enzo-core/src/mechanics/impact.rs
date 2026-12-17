//! Impact/status effects shared by entities (knockback and stun).

use crate::entities::Body;

/// Knockback/stun state applied to an entity.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ImpactState {
    /// Remaining stun time in seconds. While stunned, AI/intent may be blocked.
    pub stun: f32,
}

impl ImpactState {
    pub const NONE: Self = Self { stun: 0.0 };

    pub fn tick(&mut self, dt: f32) {
        self.stun = (self.stun - dt).max(0.0);
    }

    pub fn is_stunned(self) -> bool {
        self.stun > 0.0
    }

    pub fn apply_stun(&mut self, seconds: f32) {
        if seconds > self.stun {
            self.stun = seconds.max(0.0);
        }
    }
}

/// Applies horizontal/vertical knockback velocity to a body.
pub fn apply_knockback(body: &mut Body, dir_x: f32, force_x: f32, lift_y: f32) {
    let dir = if dir_x >= 0.0 { 1.0 } else { -1.0 };
    body.vel.x = dir * force_x;
    body.vel.y = -lift_y.abs();
}

/// Applies knockback and stun.
pub fn apply_impact(
    body: &mut Body,
    impact: &mut ImpactState,
    dir_x: f32,
    force_x: f32,
    lift_y: f32,
    stun: f32,
) {
    apply_knockback(body, dir_x, force_x, lift_y);
    impact.apply_stun(stun);
}
