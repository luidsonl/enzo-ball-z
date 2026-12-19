//! Enzotella Gun: active hands item that grants the Enzotella Shot skill.

use crate::skills::{EntityType, SkillId, NO_SKILL_LEVELS};

use super::{
    ItemCategory, ItemConsumableEffect, ItemData, ItemKind, ItemPickup, ItemRequirements,
    ItemWorldPhysics,
};
use crate::entities::{AttributeSet, Equipment, EquipmentTags};

const ENZOTELLA_GUN_SKILL_LEVELS: crate::skills::SkillLevels = {
    let mut levels = NO_SKILL_LEVELS;
    // Enzotella Gun grants Enzotella Shot level 1.
    levels[SkillId::EnzotellaShot.index()] = 1;
    levels
};

impl ItemData {
    pub const ENZOTELLA_GUN: Self = Self {
        kind: ItemKind::EnzotellaGun,
        category: ItemCategory::Hands,
        equipment: Equipment {
            tags: EquipmentTags::ENZOTELLA_GUN,
            modifiers: AttributeSet::ZERO,
            skill_levels: ENZOTELLA_GUN_SKILL_LEVELS,
        },
        requirements: ItemRequirements::new(&[EntityType::Playable], AttributeSet::ZERO),
        consumable_effect: ItemConsumableEffect::None,
        world_physics: ItemWorldPhysics::FALLING,
        pickup: ItemPickup::INTERACT,
        despawn_timer: 0.0,
    };
}

/// Visual/animation metadata co-located with the item module.
pub mod visual {
    pub const ICON: &str = "assets/items/enzotella_gun/icon.png";
    pub const WORLD_SPRITE: &str = "assets/items/enzotella_gun/world.png";
    pub const GRANTS_SKILL: &str = "enzotella_shot";
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::EquipSlot;
    use crate::skills::{skill_level, SkillId};

    #[test]
    fn enzotella_gun_is_hands_item_that_grants_enzotella_shot_level() {
        let item = ItemData::ENZOTELLA_GUN;
        assert_eq!(item.category, ItemCategory::Hands);
        assert_eq!(item.slot(), Some(EquipSlot::Hands));
        assert!(item.equipment.tags.contains(EquipmentTags::ENZOTELLA_GUN));
        assert_eq!(
            skill_level(&item.equipment.skill_levels, SkillId::EnzotellaShot),
            1
        );
    }
}
