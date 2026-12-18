//! Enzotella Gun: active hands item that grants the Enzotella Shot skill.

use crate::skills::{EntityType, SkillId, NO_SKILL_LEVELS};

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

const NUTELLA_GUN_SKILL_LEVELS: crate::skills::SkillLevels = {
    let mut levels = NO_SKILL_LEVELS;
    // Nutella Gun grants Enzotella Shot level 1.
    levels[SkillId::NutellaShot.index()] = 1;
    levels
};

impl ItemData {
    pub const NUTELLA_GUN: Self = Self {
        kind: ItemKind::NutellaGun,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::NUTELLA_GUN,
            modifiers: AttributeSet::ZERO,
            skill_levels: NUTELLA_GUN_SKILL_LEVELS,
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EquipSlot;
    use crate::skills::{skill_level, SkillId};

    #[test]
    fn nutella_gun_is_hands_item_that_grants_nutella_shot_level() {
        let item = ItemData::NUTELLA_GUN;
        assert_eq!(item.category, ItemCategory::Hands);
        assert_eq!(item.slot(), Some(EquipSlot::Hands));
        assert!(item.equipment.tags.contains(EquipmentTags::NUTELLA_GUN));
        assert_eq!(
            skill_level(&item.equipment.skill_levels, SkillId::NutellaShot),
            1
        );
    }
}
