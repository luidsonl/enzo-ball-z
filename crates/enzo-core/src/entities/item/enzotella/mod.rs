//! Enzotella: instant-use consumable variants (chocolate pot).
//! Big (36x36) restores 100% HP, medium (24x24) restores 50%, small (16x16) restores 25%.
//! Not consumed when the player's HP is already full. Sprites are reused.

use crate::math::Vec2;
use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment};

impl ItemData {
    pub const ENZOTELLA_BIG: Self = Self {
        kind: ItemKind::EnzotellaBig,
        category: ItemCategory::Consumable,
        equipment: Equipment::NONE,
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::HealFractionOfMaxHealth(1.0),
        world_physics: ItemWorldPhysics::FLOATING.with_size(Vec2::new(36.0, 36.0)),
        pickup: ItemPickup::TOUCH,
        despawn_timer: 0.0,
    };

    pub const ENZOTELLA_MEDIUM: Self = Self {
        kind: ItemKind::EnzotellaMedium,
        category: ItemCategory::Consumable,
        equipment: Equipment::NONE,
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::HealFractionOfMaxHealth(0.5),
        world_physics: ItemWorldPhysics::FLOATING.with_size(Vec2::new(24.0, 24.0)),
        pickup: ItemPickup::TOUCH,
        despawn_timer: 0.0,
    };

    pub const ENZOTELLA_SMALL: Self = Self {
        kind: ItemKind::EnzotellaSmall,
        category: ItemCategory::Consumable,
        equipment: Equipment::NONE,
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::HealFractionOfMaxHealth(0.25),
        world_physics: ItemWorldPhysics::FLOATING.with_size(Vec2::new(16.0, 16.0)),
        pickup: ItemPickup::TOUCH,
        despawn_timer: 0.0,
    };
}

/// Visual/animation metadata co-located with the item module (shared/reused sprites).
pub mod visual {
    pub const ICON: &str = "assets/items/enzotella/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/enzotella/world.png";
}
