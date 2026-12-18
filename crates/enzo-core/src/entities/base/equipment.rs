//! Equipamento: tags, modificadores de atributos e slots.
//!
//! Requisitos de movimento podem exigir tags (`SWORD`, `BOW`) além de atributos.
//! O `AttributeSet` do equipamento é somado ao do personagem antes da validação.
//!
//! Itens equipáveis vivem em [`crate::entities::item`] e declaram suas próprias restrições
//! de tipo de personagem e atributos.

use super::attributes::{AttributeId, AttributeSet};
use crate::entities::item::ItemKind;
use crate::skills::{add_skill_levels, SkillLevels, NO_SKILL_LEVELS};

/// Bitset determinístico de tags de equipamento. Novas tags entram como novas
/// constantes; requisitos combinam tags com `contains`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EquipmentTags(u16);

impl EquipmentTags {
    pub const NONE: Self = Self(0);
    pub const SWORD: Self = Self(1 << 0);
    pub const BOW: Self = Self(1 << 1);
    pub const NUTELLA_GUN: Self = Self(1 << 2);
    pub const SIXSEVEN: Self = Self(1 << 3);
    pub const CAPE: Self = Self(1 << 4);

    pub const fn new(bits: u16) -> Self {
        Self(bits)
    }

    pub const fn is_empty(self) -> bool {
        self.0 == 0
    }

    /// `true` se todas as tags de `required` estão presentes.
    pub const fn contains(self, required: Self) -> bool {
        self.0 & required.0 == required.0
    }

    pub const fn bits(self) -> u16 {
        self.0
    }

    pub const fn union(self, tag: Self) -> Self {
        Self(self.0 | tag.0)
    }

    pub fn insert(&mut self, tag: Self) {
        self.0 |= tag.0;
    }

    pub fn with(mut self, tag: Self) -> Self {
        self.0 |= tag.0;
        self
    }
}

/// Slot ocupado por um item equipado. Itens de consumo não ocupam slot.
/// New slots are appended to preserve legacy array index compatibility.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum EquipSlot {
    Hands,
    Body,
    Accessory,
    Head,
    Feet,
}

impl EquipSlot {
    pub const COUNT: usize = 5;
    pub const ALL: [Self; Self::COUNT] = [
        Self::Hands,
        Self::Body,
        Self::Accessory,
        Self::Head,
        Self::Feet,
    ];

    pub const fn index(self) -> usize {
        match self {
            Self::Hands => 0,
            Self::Body => 1,
            Self::Accessory => 2,
            Self::Head => 3,
            Self::Feet => 4,
        }
    }

    pub const fn code(self) -> u8 {
        self.index() as u8
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|s| s.code() == code)
    }
}

/// Equipamento ativo de uma entidade, agregado a partir dos itens equipados.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct Equipment {
    pub tags: EquipmentTags,
    pub modifiers: AttributeSet,
    #[cfg_attr(feature = "serde", serde(default))]
    pub skill_levels: SkillLevels,
}

impl Equipment {
    pub const NONE: Self = Self {
        tags: EquipmentTags::NONE,
        modifiers: AttributeSet::ZERO,
        skill_levels: NO_SKILL_LEVELS,
    };

    pub fn sword() -> Self {
        Self {
            tags: EquipmentTags::SWORD,
            modifiers: AttributeSet::ZERO.with(AttributeId::MELEE, 1),
            skill_levels: NO_SKILL_LEVELS,
        }
    }

    pub fn bow() -> Self {
        Self {
            tags: EquipmentTags::BOW,
            modifiers: AttributeSet::ZERO.with(AttributeId::RANGED, 1),
            skill_levels: NO_SKILL_LEVELS,
        }
    }

    pub fn has(self, tag: EquipmentTags) -> bool {
        self.tags.contains(tag)
    }

    /// Agrega os itens equipados. A ordem é fixa por slot, então o resultado é
    /// determinístico.
    pub fn from_equipped(items: &[Option<EquippedItem>; EquipSlot::COUNT]) -> Self {
        let mut tags = EquipmentTags::NONE;
        let mut modifiers = AttributeSet::ZERO;
        let mut skill_levels = NO_SKILL_LEVELS;
        for item in items.iter().flatten() {
            tags = tags.with(item.equipment.tags);
            modifiers = modifiers.merged(item.equipment.modifiers);
            skill_levels = add_skill_levels(skill_levels, item.equipment.skill_levels);
        }
        Self {
            tags,
            modifiers,
            skill_levels,
        }
    }
}

/// Item instalado em um slot. Guarda a contribuição do item, não a entidade.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct EquippedItem {
    pub slot: EquipSlot,
    pub kind: ItemKind,
    pub equipment: Equipment,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn equipment_from_item_has_tags() {
        let gun = Equipment {
            tags: EquipmentTags::NUTELLA_GUN,
            modifiers: AttributeSet::ZERO,
            skill_levels: crate::skills::NO_SKILL_LEVELS,
        };
        assert!(gun.has(EquipmentTags::NUTELLA_GUN));
        assert!(!gun.has(EquipmentTags::CAPE));
    }

    #[test]
    fn tags_require_all_bits() {
        let tags = EquipmentTags::NUTELLA_GUN.with(EquipmentTags::CAPE);
        assert!(tags.contains(EquipmentTags::NUTELLA_GUN));
        assert!(tags.contains(EquipmentTags::CAPE));
        assert!(tags.contains(EquipmentTags::NUTELLA_GUN.with(EquipmentTags::CAPE)));
        assert!(!EquipmentTags::NUTELLA_GUN.contains(EquipmentTags::CAPE));
        assert!(EquipmentTags::NONE.is_empty());
    }

    #[test]
    fn equipped_items_aggregate_by_slot() {
        let mut items = [None; EquipSlot::COUNT];
        items[EquipSlot::Hands.index()] = Some(EquippedItem {
            slot: EquipSlot::Hands,
            kind: ItemKind::NutellaGun,
            equipment: Equipment {
                tags: EquipmentTags::NUTELLA_GUN,
                modifiers: AttributeSet::ZERO,
                skill_levels: crate::skills::NO_SKILL_LEVELS,
            },
        });
        items[EquipSlot::Body.index()] = Some(EquippedItem {
            slot: EquipSlot::Body,
            kind: ItemKind::FlyingCape,
            equipment: Equipment {
                tags: EquipmentTags::CAPE,
                modifiers: AttributeSet::ZERO.with(AttributeId::HEALTH, 1),
                skill_levels: crate::skills::NO_SKILL_LEVELS,
            },
        });

        let total = Equipment::from_equipped(&items);
        assert!(total.has(EquipmentTags::NUTELLA_GUN));
        assert!(total.has(EquipmentTags::CAPE));
        assert_eq!(total.modifiers.get(AttributeId::HEALTH), 1);
    }
}
