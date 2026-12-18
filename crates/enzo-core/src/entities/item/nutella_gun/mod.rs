//! Nutella Gun: active hands item that grants the Nutella Shot skill.

use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

impl ItemData {
    pub const NUTELLA_GUN: Self = Self {
        kind: ItemKind::NutellaGun,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::NUTELLA_GUN,
            modifiers: AttributeSet::ZERO,
            skill_levels: crate::skills::NO_SKILL_LEVELS,
        },
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ICON: &str = "assets/items/nutella_gun/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/nutella_gun/world.png";
    pub const GRANTS_SKILL: &str = "nutella_shot";
}
