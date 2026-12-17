//! Itens: entidades que podem ser equipadas ou consumidas.
//!
//! Um item é uma entidade não-jogável (`EntityKind::Item`) e não é um ator.
//! Antes de equipar, o core valida o tipo de personagem e os atributos do
//! personagem contra [`ItemRequirements`].
//!
//! - **Ativos:** armas e poções. Armas ocupam o slot de arma; poções são
//!   consumidas e não ocupam slot.
//! - **Passivos:** armaduras e acessórios. Ficam equipados e contribuem com
//!   tags/modificadores enquanto durar o equipamento.
//!
//! Cada item concreto tem seu próprio arquivo em `item/`. Este módulo guarda só
//! o componente genérico e a construção da entidade-item no mundo.

pub mod amulet;
pub mod armor;
pub mod bow;
pub mod cap_67;
pub mod enzotella;
pub mod flying_cape;
pub mod headphone;
pub mod nutella_gun;
pub mod potion;
pub mod shirt_67;
pub mod sneakers_67;
pub mod sword;
pub mod sword_67;

use crate::math::Vec2;
use crate::mechanics::Locomotion;
use crate::skills::{EntityType, Skills};

use super::base::attributes::{AttributeSet, Attributes, Stats};
use super::base::components::{Health, TeamId};
use super::base::controller::Controller;
use super::base::entity::EntityKind;
use super::base::equipment::{EquipSlot, Equipment};
use super::spec::EntitySpec;

pub const ITEM_SIZE: Vec2 = Vec2::new(20.0, 20.0);

/// Como o item é usado.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ItemUsage {
    Active,
    Passive,
}

/// Categoria do item. Define o slot (ou consumo) e o uso.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ItemCategory {
    Weapon,
    Potion,
    Armor,
    Accessory,
    Headgear,
    Footwear,
}

impl ItemCategory {
    pub fn usage(self) -> ItemUsage {
        match self {
            Self::Weapon | Self::Potion => ItemUsage::Active,
            Self::Armor | Self::Accessory | Self::Headgear | Self::Footwear => ItemUsage::Passive,
        }
    }

    pub fn slot(self) -> Option<EquipSlot> {
        match self {
            Self::Weapon => Some(EquipSlot::Weapon),
            Self::Armor => Some(EquipSlot::Armor),
            Self::Accessory => Some(EquipSlot::Accessory),
            Self::Headgear => Some(EquipSlot::Head),
            Self::Footwear => Some(EquipSlot::Feet),
            Self::Potion => None,
        }
    }

    pub fn is_consumable(self) -> bool {
        matches!(self, Self::Potion)
    }
}

/// Identidade extensível de um item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ItemKind {
    Sword,
    Bow,
    Armor,
    Amulet,
    Potion,
    NutellaGun,
    Sword67,
    Cap67,
    Shirt67,
    Sneakers67,
    EnzotellaBig,
    EnzotellaMedium,
    EnzotellaSmall,
    Headphone,
    FlyingCape,
}

impl ItemKind {
    pub const ALL: [Self; 15] = [
        Self::Sword,
        Self::Bow,
        Self::Armor,
        Self::Amulet,
        Self::Potion,
        Self::NutellaGun,
        Self::Sword67,
        Self::Cap67,
        Self::Shirt67,
        Self::Sneakers67,
        Self::EnzotellaBig,
        Self::EnzotellaMedium,
        Self::EnzotellaSmall,
        Self::Headphone,
        Self::FlyingCape,
    ];

    pub const fn code(self) -> u8 {
        self as u8
    }

    pub fn from_code(code: u8) -> Option<Self> {
        Self::ALL.into_iter().find(|k| k.code() == code)
    }

    pub const fn display_name(self) -> &'static str {
        match self {
            Self::Sword => "Sword",
            Self::Bow => "Bow",
            Self::Armor => "Armor",
            Self::Amulet => "Amulet",
            Self::Potion => "Potion",
            Self::NutellaGun => "Nutella Gun",
            Self::Sword67 => "67 Sword",
            Self::Cap67 => "67 Cap",
            Self::Shirt67 => "67 Shirt",
            Self::Sneakers67 => "67 Sneakers",
            Self::EnzotellaBig => "Big Enzotella",
            Self::EnzotellaMedium => "Medium Enzotella",
            Self::EnzotellaSmall => "Small Enzotella",
            Self::Headphone => "Headphone",
            Self::FlyingCape => "Flying Cape",
        }
    }

    pub const fn id(self) -> &'static str {
        match self {
            Self::Sword => "sword",
            Self::Bow => "bow",
            Self::Armor => "armor",
            Self::Amulet => "amulet",
            Self::Potion => "potion",
            Self::NutellaGun => "nutella_gun",
            Self::Sword67 => "sword_67",
            Self::Cap67 => "cap_67",
            Self::Shirt67 => "shirt_67",
            Self::Sneakers67 => "sneakers_67",
            Self::EnzotellaBig => "enzotella_big",
            Self::EnzotellaMedium => "enzotella_medium",
            Self::EnzotellaSmall => "enzotella_small",
            Self::Headphone => "headphone",
            Self::FlyingCape => "flying_cape",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "enzotella" => Some(Self::EnzotellaBig),
            _ => Self::ALL.into_iter().find(|k| k.id() == id),
        }
    }

    pub const fn icon_path(self) -> &'static str {
        match self {
            Self::Sword => sword::visual::ICON,
            Self::Bow => bow::visual::ICON,
            Self::Armor => armor::visual::ICON,
            Self::Amulet => amulet::visual::ICON,
            Self::Potion => potion::visual::ICON,
            Self::NutellaGun => nutella_gun::visual::ICON,
            Self::Sword67 => sword_67::visual::ICON,
            Self::Cap67 => cap_67::visual::ICON,
            Self::Shirt67 => shirt_67::visual::ICON,
            Self::Sneakers67 => sneakers_67::visual::ICON,
            Self::EnzotellaBig | Self::EnzotellaMedium | Self::EnzotellaSmall => {
                enzotella::visual::ICON
            }
            Self::Headphone => headphone::visual::ICON,
            Self::FlyingCape => flying_cape::visual::ICON,
        }
    }

    pub const fn world_sprite_path(self) -> &'static str {
        match self {
            Self::Sword => sword::visual::WORLD_SPRITE,
            Self::Bow => bow::visual::WORLD_SPRITE,
            Self::Armor => armor::visual::WORLD_SPRITE,
            Self::Amulet => amulet::visual::WORLD_SPRITE,
            Self::Potion => potion::visual::WORLD_SPRITE,
            Self::NutellaGun => nutella_gun::visual::WORLD_SPRITE,
            Self::Sword67 => sword_67::visual::WORLD_SPRITE,
            Self::Cap67 => cap_67::visual::WORLD_SPRITE,
            Self::Shirt67 => shirt_67::visual::WORLD_SPRITE,
            Self::Sneakers67 => sneakers_67::visual::WORLD_SPRITE,
            Self::EnzotellaBig | Self::EnzotellaMedium | Self::EnzotellaSmall => {
                enzotella::visual::WORLD_SPRITE
            }
            Self::Headphone => headphone::visual::WORLD_SPRITE,
            Self::FlyingCape => flying_cape::visual::WORLD_SPRITE,
        }
    }

    pub fn data(self) -> ItemData {
        match self {
            Self::Sword => ItemData::SWORD,
            Self::Bow => ItemData::BOW,
            Self::Armor => ItemData::ARMOR,
            Self::Amulet => ItemData::AMULET,
            Self::Potion => ItemData::POTION,
            Self::NutellaGun => ItemData::NUTELLA_GUN,
            Self::Sword67 => ItemData::SWORD_67,
            Self::Cap67 => ItemData::CAP_67,
            Self::Shirt67 => ItemData::SHIRT_67,
            Self::Sneakers67 => ItemData::SNEAKERS_67,
            Self::EnzotellaBig => ItemData::ENZOTELLA_BIG,
            Self::EnzotellaMedium => ItemData::ENZOTELLA_MEDIUM,
            Self::EnzotellaSmall => ItemData::ENZOTELLA_SMALL,
            Self::Headphone => ItemData::HEADPHONE,
            Self::FlyingCape => ItemData::FLYING_CAPE,
        }
    }

    pub fn visual_slot(self) -> Option<EquipSlot> {
        self.data().slot()
    }
}

/// Restrições para equipar/usar um item. Só atributos do personagem contam;
/// equipamento já vestido não ajuda a cumprir o requisito de outro item.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ItemRequirements {
    pub entity_types: &'static [EntityType],
    pub min_attributes: AttributeSet,
}

impl ItemRequirements {
    pub const fn new(entity_types: &'static [EntityType], min_attributes: AttributeSet) -> Self {
        Self {
            entity_types,
            min_attributes,
        }
    }

    pub fn allows(
        self,
        entity_type: EntityType,
        attributes: AttributeSet,
    ) -> Result<(), EquipError> {
        if !self.entity_types.contains(&entity_type) {
            return Err(EquipError::WrongEntityType {
                required: self.entity_types,
                current: entity_type,
            });
        }
        if !attributes.meets_requirements(self.min_attributes) {
            return Err(EquipError::AttributesTooLow {
                required: self.min_attributes,
                current: attributes,
            });
        }
        Ok(())
    }
}

/// World-entity physics and collision behavior for dropped/spawned items
/// (modular per item type).
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ItemWorldPhysics {
    /// When true, gravity is applied each tick.
    pub gravity: bool,
    /// When true, movement resolves against solid level tiles.
    pub collides_level: bool,
    /// AABB collision/pickup box size in world units.
    pub collision_size: Vec2,
}

impl ItemWorldPhysics {
    /// Floats in place (no gravity, no level collision).
    pub const FLOATING: Self = Self {
        gravity: false,
        collides_level: false,
        collision_size: ITEM_SIZE,
    };
    /// Falls with gravity and collides with the level.
    pub const FALLING: Self = Self {
        gravity: true,
        collides_level: true,
        collision_size: ITEM_SIZE,
    };

    pub const fn with_size(mut self, size: Vec2) -> Self {
        self.collision_size = size;
        self
    }

    pub const fn with_level_collision(mut self, collides_level: bool) -> Self {
        self.collides_level = collides_level;
        self
    }
}

impl Default for ItemWorldPhysics {
    fn default() -> Self {
        Self::FALLING
    }
}

/// How a world item is collected by a player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ItemPickupMode {
    /// Collected automatically on touch/overlap.
    Touch,
    /// Collected when the player presses the action/interact key while overlapping.
    Interact,
}

/// Pickup behavior and action-button selection priority (modular per item type).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub struct ItemPickup {
    pub mode: ItemPickupMode,
    /// Higher values are preferred when multiple interactable items overlap and
    /// the action button is pressed.
    pub priority: i32,
}

impl ItemPickup {
    pub const TOUCH: Self = Self {
        mode: ItemPickupMode::Touch,
        priority: 0,
    };
    pub const INTERACT: Self = Self {
        mode: ItemPickupMode::Interact,
        priority: 0,
    };

    pub const fn with_priority(mut self, priority: i32) -> Self {
        self.priority = priority;
        self
    }
}

/// Instant-use/consumable effect applied when a consumable item is taken.
#[derive(Clone, Copy, Debug, PartialEq)]
#[cfg_attr(feature = "serde", derive(serde::Serialize, serde::Deserialize))]
pub enum ItemConsumableEffect {
    None,
    HealFixed(f32),
    /// Heals a fraction of max HP (e.g. 0.25 = 1/4). Not consumed if HP is full.
    HealFractionOfMaxHealth(f32),
}

impl ItemConsumableEffect {
    /// Returns the health amount that can be applied now (clamped to missing HP).
    pub fn resolve_heal(self, current_health: f32, max_health: f32) -> f32 {
        if max_health <= 0.0 || current_health >= max_health {
            return 0.0;
        }
        let raw = match self {
            Self::None => 0.0,
            Self::HealFixed(amount) => amount,
            Self::HealFractionOfMaxHealth(fraction) => max_health * fraction,
        };
        if raw <= 0.0 {
            0.0
        } else {
            raw.min((max_health - current_health).max(0.0))
        }
    }

    /// Whether consuming this effect should be allowed now.
    pub fn can_apply(self, current_health: f32, max_health: f32) -> bool {
        match self {
            Self::None => false,
            Self::HealFixed(_) | Self::HealFractionOfMaxHealth(_) => {
                self.resolve_heal(current_health, max_health) > 0.0
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EquipError {
    WrongEntityType {
        required: &'static [EntityType],
        current: EntityType,
    },
    AttributesTooLow {
        required: AttributeSet,
        current: AttributeSet,
    },
    NotEquippable,
}

/// Dados de um item. Itens não têm movimento, combate, IA ou vida relevante.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItemData {
    pub kind: ItemKind,
    pub category: ItemCategory,
    /// Contribuição enquanto equipado. Poções deixam em [`Equipment::NONE`].
    pub equipment: Equipment,
    pub requirements: ItemRequirements,
    /// Instant-use/consumable effect (e.g. healing on touch).
    pub consumable_effect: ItemConsumableEffect,
    /// Behavior for item entities spawned/dropped in the world.
    pub world_physics: ItemWorldPhysics,
    /// How the item is collected from the world.
    pub pickup: ItemPickup,
}

impl ItemData {
    pub fn usage(self) -> ItemUsage {
        self.category.usage()
    }

    pub fn slot(self) -> Option<EquipSlot> {
        self.category.slot()
    }

    pub fn is_consumable(self) -> bool {
        self.category.is_consumable()
    }

    /// World physics behavior for this item when spawned as a world entity.
    pub fn world_physics(self) -> ItemWorldPhysics {
        self.world_physics
    }

    /// Pickup/collection behavior for this item when spawned as a world entity.
    pub fn pickup(self) -> ItemPickup {
        self.pickup
    }

    /// Pickup mode for this item when spawned as a world entity.
    pub fn pickup_mode(self) -> ItemPickupMode {
        self.pickup.mode
    }

    /// Valida as restrições de tipo de personagem e atributos do personagem.
    pub fn can_be_equipped_by(
        self,
        entity_type: EntityType,
        character_attributes: AttributeSet,
    ) -> Result<(), EquipError> {
        if self.slot().is_none() {
            return Err(EquipError::NotEquippable);
        }
        self.requirements.allows(entity_type, character_attributes)
    }
}

impl Stats {
    /// Item não é ator: vida simbólica para reutilizar `Health`, sem movimento.
    pub fn item() -> Self {
        Self {
            walk_speed: 0.0,
            run_speed: 0.0,
            jump_speed: 0.0,
            strength: 0.0,
            max_health: 1.0,
            max_aura: 0.0,
            mogging_damage: 0.0,
        }
    }
}

impl EntitySpec {
    /// Item no mundo. Não é ator: sem movimento, combate ou IA.
    pub fn item(item: ItemData, pos: Vec2) -> Self {
        let stats = Stats::item();
        Self {
            kind: EntityKind::Item(item),
            controller: Controller::None,
            team: TeamId::NEUTRAL,
            pos,
            size: item.world_physics.collision_size,
            health: Health::full(stats.max_health),
            stats,
            attributes: Attributes::ZERO,
            equipment: Equipment::NONE,
            equipped: [None; EquipSlot::COUNT],
            locomotion: Locomotion::none(),
            skills: Skills::none(),
            velocity: Vec2::ZERO,
            visual_character: None,
            visual_profile: Default::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::entities::AttributeId;

    fn strong() -> AttributeSet {
        AttributeSet::ZERO.with(AttributeId::STRENGTH, 2)
    }

    #[test]
    fn sword_is_active_weapon_with_requirements() {
        let sword = ItemData::SWORD;
        assert_eq!(sword.usage(), ItemUsage::Active);
        assert_eq!(sword.slot(), Some(EquipSlot::Weapon));
        assert!(!sword.is_consumable());
        assert_eq!(
            sword.can_be_equipped_by(EntityType::Playable, AttributeSet::ZERO),
            Err(EquipError::AttributesTooLow {
                required: strong(),
                current: AttributeSet::ZERO,
            })
        );
        assert!(sword
            .can_be_equipped_by(EntityType::Playable, strong())
            .is_ok());
    }

    #[test]
    fn armor_and_amulet_are_passive() {
        assert_eq!(ItemData::ARMOR.usage(), ItemUsage::Passive);
        assert_eq!(ItemData::ARMOR.slot(), Some(EquipSlot::Armor));
        assert_eq!(ItemData::AMULET.usage(), ItemUsage::Passive);
        assert_eq!(ItemData::AMULET.slot(), Some(EquipSlot::Accessory));
    }

    #[test]
    fn potion_is_consumable_and_not_equippable() {
        let potion = ItemData::POTION;
        assert!(potion.is_consumable());
        assert_eq!(potion.slot(), None);
        assert_eq!(
            potion.can_be_equipped_by(
                EntityType::Playable,
                AttributeSet::ZERO.with(AttributeId::AURA, 1),
            ),
            Err(EquipError::NotEquippable)
        );
    }

    #[test]
    fn enemies_cannot_equip_playable_items() {
        assert!(matches!(
            ItemData::SWORD.can_be_equipped_by(EntityType::Enemy, strong()),
            Err(EquipError::WrongEntityType {
                current: EntityType::Enemy,
                ..
            })
        ));
    }

    #[test]
    fn sixty_seven_items_are_modular_and_equip_to_expected_slots() {
        assert_eq!(ItemKind::Sword67.data().slot(), Some(EquipSlot::Weapon));
        assert_eq!(ItemKind::Cap67.data().slot(), Some(EquipSlot::Head));
        assert_eq!(ItemKind::Shirt67.data().slot(), Some(EquipSlot::Armor));
        assert_eq!(ItemKind::Sneakers67.data().slot(), Some(EquipSlot::Feet));
        assert!(ItemKind::Sword67
            .data()
            .equipment
            .has(crate::entities::EquipmentTags::SWORD));
        assert!(ItemKind::Sword67
            .data()
            .equipment
            .has(crate::entities::EquipmentTags::SIXSEVEN));
        assert!(ItemKind::Cap67
            .data()
            .equipment
            .has(crate::entities::EquipmentTags::SIXSEVEN));
        assert_eq!(ItemKind::Sword67.id(), "sword_67");
        assert!(ItemKind::ALL.contains(&ItemKind::Cap67));
    }
}
