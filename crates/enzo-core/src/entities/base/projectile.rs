//! Generic projectile component.

use crate::skills::SkillId;

use super::entity::EntityId;

#[derive(Clone, Debug, PartialEq)]
pub struct ProjectileData {
    pub owner: EntityId,
    pub skill: SkillId,
    pub damage: f32,
    /// Targets already hit by this projectile.
    pub hits: Vec<EntityId>,
    pub lifetime: f32,
    /// Remaining travel distance in pixels. When it reaches 0, the projectile despawns.
    pub remaining_range: f32,
}
