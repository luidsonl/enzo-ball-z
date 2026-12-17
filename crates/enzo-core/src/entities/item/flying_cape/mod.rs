//! Flying Cape: passive armor that grants the Fly skill.

use crate::skills::EntityType;

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

impl ItemData {
    pub const FLYING_CAPE: Self = Self {
        kind: ItemKind::FlyingCape,
        category: ItemCategory::Armor,
        equipment: Equipment {
            tags: EquipmentTags::CAPE,
            modifiers: AttributeSet::ZERO,
            // Jump, Dash, Fly, Melee, Mogging, NutellaShot, Shout
            skill_levels: [0, 0, 1, 0, 0, 0, 0],
        },
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ID: &str = "flying_cape";
    pub const DISPLAY_NAME: &str = "Flying Cape";
    pub const VISUAL_SLOT: &str = "armor";
    pub const HIDES_HAIR: bool = false;
    pub const ICON: &str = "assets/items/flying_cape/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/flying_cape/world.png";
    pub const EQUIPPED_SPRITE: &str = "assets/items/flying_cape/equipped.png";
    pub const GRANTS_SKILL: &str = "fly";
}
