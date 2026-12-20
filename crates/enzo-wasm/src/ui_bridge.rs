//! DOM/HTML UI bridge (FFI transport layer).
//!
//! The HTML/JS DOM layer interacts with Rust only through the exported functions
//! in this module. Semantic UI actions are queued and consumed by the app/UI
//! controller; virtual input actions are merged into gameplay input. This module
//! must not contain game rules.

use std::cell::RefCell;
use std::collections::VecDeque;

use enzo_core::input::InputAction;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VirtualActionState {
    pub pressed: bool,
    pub held: bool,
}

/// Semantic UI actions emitted by DOM. The controller/app owns behavior.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UiAction {
    MenuBack,
    MenuOpenSaves,
    MenuOpenOptions,
    MenuOpenCustomize,
    MenuOpenControls,
    MenuStart {
        slot: u8,
        new_game: bool,
    },
    ControlsResetDefaults,
    ControlsSetKey {
        action: u8,
        key_index: u8,
        replace: bool,
    },
    ControlsClearAction {
        action: u8,
    },
    MenuResume,
    MenuOpenOverworld,
    OverworldEnterStage,
    MenuRequestDelete {
        slot: u8,
    },
    MenuCancelDelete,
    MenuConfirmDelete,
    SetLanguage {
        code: u8,
    }, // 0=pt-BR, 1=en
    SetMobileControls {
        mode: u8,
    },
    SetInterfaceScale {
        percent: u16,
    },
    SetInterfaceScaleAuto {
        enabled: bool,
    },
    SetMusicVolume {
        percent: u8,
    },
    SetSfxVolume {
        percent: u8,
    },
    SandboxLoadLevel {
        index: u8,
    },
    /// Screen shake intensity percent (0..100).
    SetScreenShake {
        percent: u8,
    },
    HudAllocate {
        attribute: u8,
    },
    HudRestart,
    HudOpenMenu,
    HudOpenSkills,
    LoadoutAssign {
        slot: u8,
        skill: u8,
    },
    LoadoutClear {
        slot: u8,
    },
    UnequipSlot {
        slot: u8,
    },
    SetPlayableCharacter {
        character: u8,
    },
    SetVisualProfileField {
        field: u8,
        value: u8,
    },
    // Sandbox/debug
    MenuOpenSandbox,
    SandboxUnlockDigit {
        digit: u8,
    },
    SandboxToggleSigma,
    SandboxGrantLevels {
        levels: u8,
    },
    SandboxSetLevel {
        level: u8,
    },
    SandboxResetAttrs,
    SandboxDie,
    SandboxReset,
    SandboxSetTab {
        tab: u8,
    },
    /// block_mode: 0=place, 1=remove
    SandboxSetBlockTool {
        block_mode: u8,
        block: u8,
    },
    SandboxSetEnemy {
        kind: u8,
    },
    SandboxSetItem {
        item: u8,
    },
    /// Apply current sandbox tool at screen position (canvas pixels).
    SandboxApplyAt {
        x: i32,
        y: i32,
    },
}

impl UiAction {
    /// Parse the generic `enzo_ui_action` FFI payload.
    pub fn from_ffi(code: u8, a: u8, b: u8, c: u8) -> Option<Self> {
        Some(match code {
            1 => UiAction::MenuBack,
            2 => UiAction::MenuOpenSaves,
            3 => UiAction::MenuOpenOptions,
            4 => UiAction::MenuStart {
                slot: a,
                new_game: b != 0,
            },
            5 => UiAction::MenuResume,
            42 => UiAction::MenuOpenOverworld,
            43 => UiAction::OverworldEnterStage,
            23 => UiAction::MenuOpenCustomize,
            24 => UiAction::MenuOpenControls,
            25 => UiAction::ControlsResetDefaults,
            26 => UiAction::ControlsSetKey {
                action: a,
                key_index: b,
                replace: c != 0,
            },
            27 => UiAction::ControlsClearAction { action: a },
            6 => UiAction::MenuRequestDelete { slot: a },
            7 => UiAction::MenuCancelDelete,
            8 => UiAction::MenuConfirmDelete,
            9 => UiAction::SetLanguage { code: a },
            10 => UiAction::SetMobileControls { mode: a },
            11 => UiAction::SetInterfaceScale {
                percent: (a as u16) * 256 + b as u16,
            },
            28 => UiAction::SetInterfaceScaleAuto { enabled: a != 0 },
            44 => UiAction::SetMusicVolume {
                percent: a.min(100),
            },
            45 => UiAction::SetSfxVolume {
                percent: a.min(100),
            },
            46 => UiAction::SandboxLoadLevel { index: a },
            41 => UiAction::SetScreenShake {
                percent: a.min(100),
            },
            12 => UiAction::HudAllocate { attribute: a },
            14 => UiAction::HudRestart,
            15 => UiAction::HudOpenMenu,
            16 => UiAction::HudOpenSkills,
            20 => UiAction::UnequipSlot { slot: a },
            21 => UiAction::SetPlayableCharacter { character: a },
            22 => UiAction::SetVisualProfileField { field: a, value: b },
            29 => UiAction::MenuOpenSandbox,
            30 => UiAction::SandboxUnlockDigit { digit: a },
            31 => UiAction::SandboxToggleSigma,
            32 => UiAction::SandboxGrantLevels { levels: a.max(1) },
            33 => UiAction::SandboxSetLevel { level: a.max(1) },
            34 => UiAction::SandboxResetAttrs,
            35 => UiAction::SandboxDie,
            36 => UiAction::SandboxReset,
            37 => UiAction::SandboxSetTab { tab: a },
            38 => UiAction::SandboxSetBlockTool {
                block_mode: a,
                block: b,
            },
            39 => UiAction::SandboxSetEnemy { kind: a },
            40 => UiAction::SandboxSetItem { item: a },
            _ => return None,
        })
    }
}

#[derive(Clone, Debug, Default)]
pub struct BridgeState {
    pub actions: [VirtualActionState; 32],
    pub ui_state_json: String,
    pub overlay_state_json: String,
    pub pending_ui_actions: VecDeque<UiAction>,
    pub pending_message_dismiss: VecDeque<u32>,
    /// 0=off, 1=on, 2=auto (default).
    pub mobile_controls_mode: u8,
    /// RGBA preview image for HTML canvas (e.g. character editor).
    pub preview_width: u16,
    pub preview_height: u16,
    pub preview_rgba: Vec<u8>,
    pub audio_music_id: Option<String>,
    pub audio_sfx_queue: Vec<String>,
    pub audio_volume_music: f32,
    pub audio_volume_sfx: f32,
    pub audio_dirty: bool,
}

impl BridgeState {
    fn new() -> Self {
        Self {
            mobile_controls_mode: 2,
            audio_volume_music: 0.7,
            audio_volume_sfx: 0.8,
            audio_dirty: true,
            ..Self::default()
        }
    }
}

thread_local! {
    static BRIDGE: RefCell<BridgeState> = RefCell::new(BridgeState::new());
}

pub fn with_bridge<R>(f: impl FnOnce(&BridgeState) -> R) -> R {
    BRIDGE.with(|b| f(&b.borrow()))
}

pub fn with_bridge_mut<R>(f: impl FnOnce(&mut BridgeState) -> R) -> R {
    BRIDGE.with(|b| f(&mut b.borrow_mut()))
}

pub fn action_down(code: u8) {
    if let Some(action) = InputAction::from_code(code) {
        with_bridge_mut(|b| {
            let s = &mut b.actions[action.code() as usize];
            s.pressed = true;
            s.held = true;
        });
    }
}

pub fn action_up(code: u8) {
    if let Some(action) = InputAction::from_code(code) {
        with_bridge_mut(|b| {
            b.actions[action.code() as usize].held = false;
        });
    }
}

pub fn take_virtual_action(action: InputAction) -> VirtualActionState {
    with_bridge_mut(|b| {
        let idx = action.code() as usize;
        let state = b.actions[idx];
        b.actions[idx].pressed = false;
        state
    })
}

pub fn peek_virtual_action(action: InputAction) -> VirtualActionState {
    with_bridge(|b| b.actions[action.code() as usize])
}

pub fn clear_virtual_pressed(action: InputAction) {
    with_bridge_mut(|b| b.actions[action.code() as usize].pressed = false);
}

pub fn push_ui_action(action: UiAction) {
    with_bridge_mut(|b| b.pending_ui_actions.push_back(action));
}

pub fn drain_ui_actions() -> Vec<UiAction> {
    with_bridge_mut(|b| b.pending_ui_actions.drain(..).collect())
}

pub fn set_ui_state_json(json: String) {
    with_bridge_mut(|b| b.ui_state_json = json);
}

pub fn ui_state_json() -> String {
    with_bridge(|b| b.ui_state_json.clone())
}

pub fn set_overlay_state_json(json: String) {
    with_bridge_mut(|b| b.overlay_state_json = json);
}

pub fn overlay_state_json() -> String {
    with_bridge(|b| b.overlay_state_json.clone())
}

pub fn enqueue_message_dismiss(id: u32) {
    with_bridge_mut(|b| b.pending_message_dismiss.push_back(id));
}

pub fn drain_message_dismiss() -> Vec<u32> {
    with_bridge_mut(|b| b.pending_message_dismiss.drain(..).collect())
}

pub fn set_mobile_controls_mode(mode: u8) {
    with_bridge_mut(|b| b.mobile_controls_mode = mode.min(2));
}

pub fn mobile_controls_mode() -> u8 {
    with_bridge(|b| b.mobile_controls_mode)
}

// --- Wasm exports for JS ---

#[no_mangle]
pub extern "C" fn enzo_action_down(code: u8) {
    action_down(code);
}

#[no_mangle]
pub extern "C" fn enzo_action_up(code: u8) {
    action_up(code);
}

#[no_mangle]
pub extern "C" fn enzo_loadout_assign(slot: u8, skill: u8) {
    push_ui_action(UiAction::LoadoutAssign { slot, skill });
}

#[no_mangle]
pub extern "C" fn enzo_loadout_clear(slot: u8) {
    push_ui_action(UiAction::LoadoutClear { slot });
}

#[no_mangle]
pub extern "C" fn enzo_unequip_slot(slot_code: u8) {
    push_ui_action(UiAction::UnequipSlot { slot: slot_code });
}

#[no_mangle]
pub extern "C" fn enzo_set_character(character_code: u8) {
    push_ui_action(UiAction::SetPlayableCharacter {
        character: character_code,
    });
}

#[no_mangle]
pub extern "C" fn enzo_set_visual_profile_field(field: u8, value: u8) {
    push_ui_action(UiAction::SetVisualProfileField { field, value });
}

/// Generic UI action bridge.
/// Codes:
/// 1=menu back, 2=open saves, 3=open options, 4=start(slot=a,new=b),
/// 5=resume, 6=request delete(slot=a), 7=cancel delete, 8=confirm delete,
/// 9=set language(a), 10=set mobile controls(a), 11=set interface scale percent(a*256+b),
/// 12=allocate attribute(a), 13=confirm level up, 14=restart, 15=open menu, 16=open skills,
/// 20=unequip slot(a=slot code),
/// 21=set playable character(a=code), 22=set visual profile field(a=field,b=value),
/// 23=open customize, 24=open controls, 25=reset controls to defaults,
/// 26=set control key(a=input action code,b=supported key index,c=1 replace/0 add), 27=clear action keys(a=input action code),
/// 28=set interface scale auto(a=1/0)
/// 29=open sandbox, 30=sandbox unlock digit(a), 31=toggle sigma, 32=grant levels(a),
/// 33=set level(a), 34=reset attrs, 35=die, 36=reset sandbox, 37=set tab(a),
/// 38=set block tool(a=mode 0 place/1 remove,b=block code), 39=set enemy(a=kind), 40=set item(a=item code)
#[no_mangle]
pub extern "C" fn enzo_ui_action(code: u8, a: u8, b: u8, c: u8) {
    if let Some(action) = UiAction::from_ffi(code, a, b, c) {
        push_ui_action(action);
    }
}

/// Apply current sandbox debug tool at normalized canvas coordinates (0..1).
#[no_mangle]
pub extern "C" fn enzo_sandbox_apply(x: f32, y: f32) {
    push_ui_action(UiAction::SandboxApplyAt {
        // Keep subpixel precision by scaling normalized coords.
        x: (x.clamp(0.0, 1.0) * 1_000_000.0) as i32,
        y: (y.clamp(0.0, 1.0) * 1_000_000.0) as i32,
    });
}

/// Sets the effective interface scale at runtime without persisting a user preference.
/// Used for automatic device defaults (e.g. mobile 100%, desktop 125%) when no saved
/// preference exists.
#[no_mangle]
pub extern "C" fn enzo_set_interface_scale_runtime(scale_x100: u16) {
    let scale = (scale_x100 as f32 / 100.0).clamp(0.75, 2.0);
    crate::ui::set_interface_scale(scale);
}

thread_local! {
    static UI_STATE_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn refresh_ui_state_buf() -> usize {
    UI_STATE_BUF.with(|buf| {
        let mut buf = buf.borrow_mut();
        buf.clear();
        buf.extend_from_slice(ui_state_json().as_bytes());
        buf.len()
    })
}

#[no_mangle]
pub extern "C" fn enzo_ui_state_ptr() -> *const u8 {
    refresh_ui_state_buf();
    UI_STATE_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn enzo_ui_state_len() -> u32 {
    UI_STATE_BUF.with(|buf| buf.borrow().len() as u32)
}

thread_local! {
    static OVERLAY_STATE_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn refresh_overlay_state_buf() -> usize {
    OVERLAY_STATE_BUF.with(|buf| {
        let mut buf = buf.borrow_mut();
        buf.clear();
        buf.extend_from_slice(overlay_state_json().as_bytes());
        buf.len()
    })
}

#[no_mangle]
pub extern "C" fn enzo_overlay_state_ptr() -> *const u8 {
    refresh_overlay_state_buf();
    OVERLAY_STATE_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn enzo_overlay_state_len() -> u32 {
    OVERLAY_STATE_BUF.with(|buf| buf.borrow().len() as u32)
}

#[no_mangle]
pub extern "C" fn enzo_message_dismiss(id: u32) {
    enqueue_message_dismiss(id);
}

#[no_mangle]
pub extern "C" fn enzo_mobile_controls_mode() -> u8 {
    mobile_controls_mode()
}

pub fn set_character_preview(width: u16, height: u16, rgba: Vec<u8>) {
    with_bridge_mut(|b| {
        b.preview_width = width;
        b.preview_height = height;
        b.preview_rgba = rgba;
    });
}

pub fn push_audio_sfx(id: &str) {
    with_bridge_mut(|b| {
        b.audio_sfx_queue.push(id.to_owned());
        b.audio_dirty = true;
    });
}

pub fn set_audio_music(id: Option<&str>) {
    with_bridge_mut(|b| {
        let next = id.map(|s| s.to_owned());
        if b.audio_music_id != next {
            b.audio_music_id = next;
            b.audio_dirty = true;
        }
    });
}

pub fn set_audio_volumes(music: f32, sfx: f32) {
    with_bridge_mut(|b| {
        b.audio_volume_music = music.clamp(0.0, 1.0);
        b.audio_volume_sfx = sfx.clamp(0.0, 1.0);
        b.audio_dirty = true;
    });
}

pub fn audio_state_json() -> String {
    with_bridge(|b| {
        let music = match &b.audio_music_id {
            Some(id) => format!("\"{}\"", id.replace('\\', "\\\\").replace('\"', "\\\"")),
            None => "null".to_string(),
        };
        let mut events = String::new();
        for (i, id) in b.audio_sfx_queue.iter().enumerate() {
            if i > 0 {
                events.push(',');
            }
            events.push_str(&format!(
                "{{\"kind\":\"sfx\",\"id\":\"{}\"}}",
                id.replace('\\', "\\\\").replace('\"', "\\\"")
            ));
        }
        format!(
            "{{\"music\":{},\"musicVolume\":{:.3},\"sfxVolume\":{:.3},\"events\":[{}]}}",
            music, b.audio_volume_music, b.audio_volume_sfx, events
        )
    })
}

pub fn clear_audio_queue() {
    with_bridge_mut(|b| {
        b.audio_sfx_queue.clear();
        // keep music/dirty as-is? dirty remains so JS can pick up music changes; but queue cleared.
    });
}

thread_local! {
    static AUDIO_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn refresh_audio_buf() -> usize {
    AUDIO_BUF.with(|buf| {
        let mut buf = buf.borrow_mut();
        buf.clear();
        buf.extend_from_slice(audio_state_json().as_bytes());
        buf.len()
    })
}

#[no_mangle]
pub extern "C" fn enzo_audio_ptr() -> *const u8 {
    refresh_audio_buf();
    AUDIO_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn enzo_audio_len() -> u32 {
    AUDIO_BUF.with(|buf| buf.borrow().len() as u32)
}

#[no_mangle]
pub extern "C" fn enzo_audio_clear() {
    clear_audio_queue();
}

#[no_mangle]
pub extern "C" fn enzo_audio_music_volume_x100() -> u8 {
    with_bridge(|b| (b.audio_volume_music * 100.0).round().clamp(0.0, 100.0) as u8)
}

#[no_mangle]
pub extern "C" fn enzo_audio_sfx_volume_x100() -> u8 {
    with_bridge(|b| (b.audio_volume_sfx * 100.0).round().clamp(0.0, 100.0) as u8)
}

pub fn clear_character_preview() {
    with_bridge_mut(|b| {
        b.preview_width = 0;
        b.preview_height = 0;
        b.preview_rgba.clear();
    });
}

#[no_mangle]
pub extern "C" fn enzo_preview_width() -> u16 {
    with_bridge(|b| b.preview_width)
}

#[no_mangle]
pub extern "C" fn enzo_preview_height() -> u16 {
    with_bridge(|b| b.preview_height)
}

#[no_mangle]
pub extern "C" fn enzo_preview_ptr() -> *const u8 {
    with_bridge(|b| b.preview_rgba.as_ptr())
}

#[no_mangle]
pub extern "C" fn enzo_preview_len() -> usize {
    with_bridge(|b| b.preview_rgba.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    use enzo_core::input::InputAction;

    #[test]
    fn virtual_action_roundtrip() {
        action_up(InputAction::Slot1.code());
        let _ = take_virtual_action(InputAction::Slot1);

        action_down(InputAction::Slot1.code());
        let s = peek_virtual_action(InputAction::Slot1);
        assert!(s.pressed && s.held);
        let t = take_virtual_action(InputAction::Slot1);
        assert!(t.pressed && t.held);
        let after = peek_virtual_action(InputAction::Slot1);
        assert!(!after.pressed && after.held);
        action_up(InputAction::Slot1.code());
        assert!(!peek_virtual_action(InputAction::Slot1).held);
    }

    #[test]
    fn ignores_unknown_action_codes() {
        action_down(255);
        action_up(255);
        enzo_ui_action(255, 0, 0, 0);
    }

    #[test]
    fn ui_action_queue_drains() {
        let _ = drain_ui_actions();
        push_ui_action(UiAction::MenuBack);
        push_ui_action(UiAction::HudOpenMenu);
        let actions = drain_ui_actions();
        assert_eq!(actions.len(), 2);
        assert!(drain_ui_actions().is_empty());
    }

    #[test]
    fn parses_ffi_ui_actions() {
        assert_eq!(UiAction::from_ffi(1, 0, 0, 0), Some(UiAction::MenuBack));
        assert_eq!(
            UiAction::from_ffi(4, 2, 1, 0),
            Some(UiAction::MenuStart {
                slot: 2,
                new_game: true
            })
        );
        assert_eq!(
            UiAction::from_ffi(29, 0, 0, 0),
            Some(UiAction::MenuOpenSandbox)
        );
        assert_eq!(
            UiAction::from_ffi(30, 6, 0, 0),
            Some(UiAction::SandboxUnlockDigit { digit: 6 })
        );
        assert_eq!(
            UiAction::from_ffi(38, 0, 2, 0),
            Some(UiAction::SandboxSetBlockTool {
                block_mode: 0,
                block: 2
            })
        );
        assert_eq!(UiAction::from_ffi(255, 0, 0, 0), None);
    }
}
