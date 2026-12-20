//! Persistência local da progressão e das preferências.

use enzo_core::progression::{SaveData, SAVE_VERSION, SAVE_VERSION_V1};
use quad_storage::STORAGE;

use crate::i18n::Language;

pub const SLOT_COUNT: usize = 3;
pub const LEGACY_KEY: &str = "enzoballz.save.v1";
pub const SLOT_KEY_PREFIX: &str = "enzoballz.save.slot";
pub const LANGUAGE_KEY: &str = "enzoballz.language";
pub const INTERFACE_SCALE_KEY: &str = "enzoballz.interface_scale";
pub const INTERFACE_SCALE_AUTO_KEY: &str = "enzoballz.interface_scale_auto";
pub const MOBILE_CONTROLS_KEY: &str = "enzoballz.mobile_controls";
pub const MUSIC_VOLUME_KEY: &str = "enzoballz.music_volume";
pub const SFX_VOLUME_KEY: &str = "enzoballz.sfx_volume";
pub const SCREEN_SHAKE_KEY: &str = "enzoballz.screen_shake";
pub const OVERWORLD_SLOT_KEY_PREFIX: &str = "enzoballz.overworld.slot";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MobileControlsMode {
    On,
    Off,
    #[default]
    Auto,
}

impl MobileControlsMode {
    pub const ALL: [MobileControlsMode; 3] = [
        MobileControlsMode::On,
        MobileControlsMode::Off,
        MobileControlsMode::Auto,
    ];

    pub fn code(self) -> &'static str {
        match self {
            MobileControlsMode::On => "on",
            MobileControlsMode::Off => "off",
            MobileControlsMode::Auto => "auto",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        match code {
            "on" => Some(MobileControlsMode::On),
            "off" => Some(MobileControlsMode::Off),
            "auto" => Some(MobileControlsMode::Auto),
            _ => None,
        }
    }

    pub fn bridge_code(self) -> u8 {
        match self {
            MobileControlsMode::Off => 0,
            MobileControlsMode::On => 1,
            MobileControlsMode::Auto => 2,
        }
    }
}

pub fn slot_key(slot: usize) -> String {
    format!("{SLOT_KEY_PREFIX}.{slot}.v2")
}

pub fn slot_key_v1(slot: usize) -> String {
    format!("{SLOT_KEY_PREFIX}.{slot}.v1")
}

pub fn overworld_slot_key(slot: usize) -> String {
    format!("{OVERWORLD_SLOT_KEY_PREFIX}.{slot}.v1")
}

/// Lê o save de um slot, migrando v1 quando necessário.
pub fn load_slot(slot: usize) -> Option<SaveData> {
    if slot >= SLOT_COUNT {
        return None;
    }

    if let Some(raw) = read_key(&slot_key(slot)) {
        if let Some(data) = parse_save(&raw) {
            return Some(data);
        }
    }

    // Fallback v1 por slot
    if let Some(raw) = read_key(&slot_key_v1(slot)) {
        if let Some(data) = parse_save(&raw) {
            let _ = store_slot(slot, &data);
            return Some(data);
        }
    }

    // Migração silenciosa: o save antigo de slot único vira o slot 0.
    if slot == 0 {
        if let Some(raw) = read_key(LEGACY_KEY) {
            if let Some(data) = parse_save(&raw) {
                let _ = store_slot(0, &data);
                return Some(data);
            }
        }
    }

    None
}

pub fn load_slots() -> [Option<SaveData>; SLOT_COUNT] {
    std::array::from_fn(load_slot)
}

pub fn store_slot(slot: usize, data: &SaveData) -> Result<(), String> {
    if slot >= SLOT_COUNT {
        return Err(format!("slot {slot} inválido"));
    }
    let mut data = *data;
    data.version = SAVE_VERSION;
    let json = serde_json::to_string(&data).map_err(|err| err.to_string())?;
    write_key(&slot_key(slot), &json)
}

pub fn delete_slot(slot: usize) -> Result<(), String> {
    if slot >= SLOT_COUNT {
        return Err(format!("slot {slot} inválido"));
    }
    remove_key(&slot_key(slot))?;
    remove_key(&overworld_slot_key(slot))
}

pub fn load_language() -> Language {
    read_key(LANGUAGE_KEY)
        .and_then(|code| Language::from_code(&code))
        .unwrap_or_default()
}

pub fn store_language(language: Language) -> Result<(), String> {
    write_key(LANGUAGE_KEY, language.code())
}

pub fn load_stored_interface_scale() -> Option<f32> {
    read_key(INTERFACE_SCALE_KEY).and_then(|raw| {
        raw.parse::<f32>()
            .ok()
            .filter(|&v| (0.75..=2.0).contains(&v))
    })
}

/// Returns the user-saved interface scale, if any. Defaults to 125% when no
/// explicit preference is stored; device-specific automatic defaults (e.g.
/// mobile 100%) may be applied at runtime by the UI bootstrap/bridge.
pub fn load_interface_scale() -> f32 {
    load_stored_interface_scale().unwrap_or(1.25)
}

pub fn store_interface_scale(interface_scale: f32) -> Result<(), String> {
    if !(0.75..=2.0).contains(&interface_scale) {
        return Err("interface scale out of valid range".to_owned());
    }
    write_key(INTERFACE_SCALE_KEY, &interface_scale.to_string())
}

pub fn load_interface_scale_auto() -> bool {
    match read_key(INTERFACE_SCALE_AUTO_KEY).as_deref() {
        Some("1") | Some("true") | Some("on") => true,
        Some("0") | Some("false") | Some("off") => false,
        _ => load_stored_interface_scale().is_none(),
    }
}

pub fn store_interface_scale_auto(auto: bool) -> Result<(), String> {
    write_key(INTERFACE_SCALE_AUTO_KEY, if auto { "1" } else { "0" })
}

pub fn load_mobile_controls_mode() -> MobileControlsMode {
    read_key(MOBILE_CONTROLS_KEY)
        .and_then(|code| MobileControlsMode::from_code(&code))
        .unwrap_or_default()
}

pub fn store_mobile_controls_mode(mode: MobileControlsMode) -> Result<(), String> {
    write_key(MOBILE_CONTROLS_KEY, mode.code())
}

fn clamp_volume(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        1.0
    }
}

pub fn load_music_volume() -> f32 {
    read_key(MUSIC_VOLUME_KEY)
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_volume)
        .unwrap_or(0.7)
}

pub fn store_music_volume(volume: f32) -> Result<(), String> {
    write_key(MUSIC_VOLUME_KEY, &clamp_volume(volume).to_string())
}

pub fn load_sfx_volume() -> f32 {
    read_key(SFX_VOLUME_KEY)
        .and_then(|raw| raw.trim().parse::<f32>().ok())
        .map(clamp_volume)
        .unwrap_or(0.8)
}

pub fn store_sfx_volume(volume: f32) -> Result<(), String> {
    write_key(SFX_VOLUME_KEY, &clamp_volume(volume).to_string())
}

/// Screen shake intensity as percent (0..100). Defaults to 100 when unset.
pub fn load_screen_shake_percent() -> u8 {
    read_key(SCREEN_SHAKE_KEY)
        .and_then(|raw| raw.parse::<u8>().ok())
        .filter(|&v| v <= 100)
        .unwrap_or(100)
}

pub fn store_screen_shake_percent(percent: u8) -> Result<(), String> {
    if percent > 100 {
        return Err(format!("screen shake percent {percent} inválido"));
    }
    write_key(SCREEN_SHAKE_KEY, &percent.to_string())
}

fn parse_save(raw: &str) -> Option<SaveData> {
    match serde_json::from_str::<SaveData>(raw) {
        Ok(data) => data.migrate().or_else(|| {
            macroquad::logging::warn!("save: versão incompatível");
            None
        }),
        Err(err) => {
            // Tenta interpretar campos v1 sem loadout se o formato antigo falhar por detalhe.
            if let Ok(mut value) = serde_json::from_str::<serde_json::Value>(raw) {
                if value.get("version").and_then(|v| v.as_u64()) == Some(SAVE_VERSION_V1 as u64) {
                    if let Ok(data) = serde_json::from_value::<SaveData>(value.take()) {
                        return data.migrate();
                    }
                }
            }
            macroquad::logging::warn!("save: JSON inválido: {err}");
            None
        }
    }
}

fn read_key(key: &str) -> Option<String> {
    let storage = match STORAGE.lock() {
        Ok(storage) => storage,
        Err(_) => {
            macroquad::logging::warn!("save: não foi possível acessar o storage");
            return None;
        }
    };
    storage.get(key)
}

fn write_key(key: &str, value: &str) -> Result<(), String> {
    let mut storage = STORAGE
        .lock()
        .map_err(|_| "storage indisponível".to_string())?;
    storage.set(key, value);
    Ok(())
}

fn remove_key(key: &str) -> Result<(), String> {
    let mut storage = STORAGE
        .lock()
        .map_err(|_| "storage indisponível".to_string())?;
    storage.remove(key);
    Ok(())
}

const DRAFT_CHARACTER_KEY: &str = "enzoballz.draft_character";
const DRAFT_VISUAL_PROFILE_KEY: &str = "enzoballz.draft_visual_profile";

fn random_visual_profile() -> enzo_core::entities::VisualProfile {
    use macroquad::rand::{gen_range, srand};
    srand(macroquad::miniquad::date::now().to_bits());
    enzo_core::entities::VisualProfile {
        skin_tone: gen_range(0u8, 10),
        hair_style: gen_range(0u8, 8),
        hair_color: gen_range(0u8, 10),
        face: gen_range(0u8, 8),
        outfit_top: gen_range(0u8, 12),
        outfit_top_detail1: gen_range(0u8, 12),
        outfit_top_detail2: gen_range(0u8, 12),
        outfit_bottom: gen_range(0u8, 12),
        shoes: gen_range(0u8, 12),
    }
}

fn random_character() -> enzo_core::entities::PlayableCharacter {
    use macroquad::rand::{gen_range, srand};
    srand(macroquad::miniquad::date::now().to_bits());
    match gen_range(0u8, 2) {
        0 => enzo_core::entities::PlayableCharacter::Enzo,
        _ => enzo_core::entities::PlayableCharacter::Valentina,
    }
}

pub fn load_draft_character() -> enzo_core::entities::PlayableCharacter {
    if let Some(character) = read_key(DRAFT_CHARACTER_KEY)
        .and_then(|raw| raw.trim().parse::<u8>().ok())
        .and_then(enzo_core::entities::PlayableCharacter::from_code)
    {
        return character;
    }
    let character = random_character();
    let _ = store_draft_character(character);
    character
}

pub fn store_draft_character(
    character: enzo_core::entities::PlayableCharacter,
) -> Result<(), String> {
    write_key(DRAFT_CHARACTER_KEY, &character.code().to_string())
}

pub fn load_draft_visual_profile(
    character: enzo_core::entities::PlayableCharacter,
) -> enzo_core::entities::VisualProfile {
    if let Some(profile) = read_key(DRAFT_VISUAL_PROFILE_KEY)
        .and_then(|raw| serde_json::from_str::<enzo_core::entities::VisualProfile>(&raw).ok())
    {
        return profile;
    }
    let profile = random_visual_profile();
    let _ = store_draft_visual_profile(profile);
    let _ = character;
    profile
}

pub fn store_draft_visual_profile(
    profile: enzo_core::entities::VisualProfile,
) -> Result<(), String> {
    let raw = serde_json::to_string(&profile).map_err(|err| err.to_string())?;
    write_key(DRAFT_VISUAL_PROFILE_KEY, &raw)
}

const KEYBINDINGS_KEY: &str = "enzoballz.keybindings";

pub fn load_keybindings() -> crate::input::KeyBindings {
    read_key(KEYBINDINGS_KEY)
        .and_then(|raw| serde_json::from_str::<serde_json::Value>(&raw).ok())
        .and_then(|v| crate::input::KeyBindings::from_serializable(&v))
        .unwrap_or_default()
}

pub fn store_keybindings(bindings: &crate::input::KeyBindings) -> Result<(), String> {
    let value = serde_json::Value::Object(bindings.to_serializable());
    let raw = serde_json::to_string(&value).map_err(|err| err.to_string())?;
    write_key(KEYBINDINGS_KEY, &raw)
}

pub fn load_overworld_slot(slot: usize) -> enzo_core::overworld::OverworldSaveData {
    if slot >= SLOT_COUNT {
        return enzo_core::overworld::OverworldSaveData::default();
    }
    read_key(&overworld_slot_key(slot))
        .and_then(|raw| serde_json::from_str::<enzo_core::overworld::OverworldSaveData>(&raw).ok())
        .and_then(|d| d.migrate())
        .unwrap_or_default()
}

pub fn store_overworld_slot(slot: usize, data: &enzo_core::overworld::OverworldSaveData) {
    if slot >= SLOT_COUNT {
        return;
    }
    if let Ok(raw) = serde_json::to_string(data) {
        STORAGE.lock().unwrap().set(&overworld_slot_key(slot), &raw);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use enzo_core::entities::Attributes;
    use enzo_core::skills::Loadout;

    fn sample() -> SaveData {
        SaveData {
            version: SAVE_VERSION,
            character: Default::default(),
            visual_profile: Default::default(),
            level: 4,
            xp: 42.0,
            points: 2,
            attributes: Attributes {
                speed: 1,
                strength: 2,
                health: 3,
                aura: 4,
                ego: 0,
            },
            loadout: Loadout::player_default(),
        }
    }

    #[test]
    fn save_json_roundtrip_preserves_progress() {
        let data = sample();
        let json = serde_json::to_string(&data).unwrap();
        let parsed = parse_save(&json).unwrap();
        assert_eq!(parsed.level, data.level);
        assert_eq!(parsed.loadout, data.loadout);
    }

    #[test]
    fn every_slot_has_a_distinct_key() {
        let keys: Vec<String> = (0..SLOT_COUNT).map(slot_key).collect();
        assert_ne!(keys[0], keys[1]);
        assert_ne!(keys[1], keys[2]);
        assert!(load_slot(SLOT_COUNT).is_none());
        assert!(store_slot(SLOT_COUNT, &sample()).is_err());
    }
}
