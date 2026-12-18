//! Bow: active hands item that requires Speed.

use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeId, AttributeSet, Equipment, EquipmentTags};

impl ItemData {
    pub const BOW: Self = Self {
        kind: ItemKind::Bow,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::BOW,
            modifiers: AttributeSet::ZERO.with(AttributeId::RANGED, 1),
            skill_levels: crate::skills::NO_SKILL_LEVELS,
        },
        requirements: ItemRequirements::new(
            &[EntityType::Playable],
            AttributeSet::ZERO.with(AttributeId::SPEED, 2),
        ),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ICON: &str = "assets/items/bow/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/bow/world.png";
}
