//! Loop principal: menu, sessão de jogo, tick fixo, eventos e desenho.
//!
//! O `app` orquestra duas cenas: o menu inicial e uma sessão de jogo. A
//! simulação continua isolada em [`World`]; o cliente acumula tempo de frame e
//! avança o mundo em passos exatos de `1/60 s`. O render interpola entre o
//! snapshot anterior e o atual.

use enzo_core::entities::EntityId;
use enzo_core::events::GameEvent;
use enzo_core::input::{Attribute, PlayerCommand, TickInput};
use enzo_core::levels::LEVEL_1;
use enzo_core::map::LevelError;
use enzo_core::progression::SaveData;
use enzo_core::snapshot::WorldSnapshot;
use enzo_core::world::World;
use enzo_core::DT;
use macroquad::prelude::*;

use crate::camera::GameCamera;
use crate::convert::to_vec2;
use crate::effects::Effects;
use crate::hud::{Hud, HudAction};
use crate::i18n::{I18n, Text};
use crate::input::InputState;
use crate::menu::{Menu, MenuAction};
use crate::pointer::Pointer;
use crate::render::{self, Background};
use crate::save;
use crate::sprites::Sprites;
use crate::tiles::TileRenderer;
use crate::ui;
use crate::ui_bridge;
use crate::ui_controller;

/// Limite de tempo de frame aceito de uma vez. Evita "espiral da morte" quando
/// a aba fica em segundo plano e o navegador entrega um delta enorme.
const MAX_FRAME_TIME: f32 = 0.2;
/// Ticks simulados no máximo por frame. Se o frame atrasou, o resto do tempo é
/// descartado em vez de tentar recuperar tudo de uma vez e travar ainda mais.
const MAX_TICKS_PER_FRAME: u32 = 5;
const HINT_TIME: f32 = 14.0;
const SAVE_TOAST_TIME: f32 = 1.8;

const AURA: Color = Color::new(0.369, 0.949, 1.0, 1.0);
const GOLD: Color = Color::new(0.965, 0.769, 0.271, 1.0);
const RED: Color = Color::new(1.0, 0.42, 0.37, 1.0);
const PURPLE: Color = Color::new(0.722, 0.545, 1.0, 1.0);
const STEEL: Color = Color::new(0.82, 0.86, 0.94, 1.0);

enum Scene {
    Menu(Menu),
    Overworld(Box<OverworldSession>),
    Game(Box<GameSession>),
    MenuOverGame {
        menu: Menu,
        game: Box<GameSession>,
    },
    MenuOverOverworld {
        menu: Menu,
        overworld: Box<OverworldSession>,
    },
}

enum Transition {
    None,
    Start {
        slot: usize,
        save: Option<SaveData>,
    },
    StartSandbox,
    EnterStage {
        slot: usize,
        save: Option<SaveData>,
        stage_id: String,
        level_source: String,
        overworld: enzo_core::overworld::OverworldSaveData,
    },
    OpenMenu,
    Resume,
}

pub struct App {
    scene: Scene,
    sprites: Sprites,
    i18n: I18n,
    pointer: Pointer,
    ui_publish_accum: f32,
    time: f32,
    bindings: crate::input::KeyBindings,
    character_preview_target: Option<RenderTarget>,
}

impl App {
    pub async fn new() -> Self {
        let sprites = Sprites::new();
        let bindings = save::load_keybindings();
        ui_bridge::set_audio_volumes(save::load_music_volume(), save::load_sfx_volume());
        ui_bridge::set_audio_music(Some("menu_theme"));
        let mut menu = Menu::new();
        menu.bindings = bindings.clone();
        let app = Self {
            scene: Scene::Menu(menu),
            sprites,
            i18n: I18n::new(save::load_language()),
            pointer: Pointer::default(),
            ui_publish_accum: 0.0,
            time: 0.0,
            bindings,
            character_preview_target: None,
        };

        if save::load_interface_scale_auto() {
            ui::set_interface_scale(1.25);
        } else {
            ui::set_interface_scale(save::load_interface_scale());
        }
        ui_bridge::set_mobile_controls_mode(save::load_mobile_controls_mode().bridge_code());

        app
    }

    pub async fn run(&mut self) {
        loop {
            let frame_dt = get_frame_time().clamp(0.0, MAX_FRAME_TIME);
            self.time += frame_dt;
            self.pointer.poll();

            let ui_actions = ui_bridge::drain_ui_actions();
            let had_ui_actions = !ui_actions.is_empty();
            if had_ui_actions {
                self.handle_ui_actions(ui_actions).await;
            }

            // Safety: prevent black flashes when assets load or draw paths miss.
            clear_background(Color::from_rgba(16, 16, 28, 255));
            let mut preview_req: Option<(
                enzo_core::entities::PlayableCharacter,
                enzo_core::entities::VisualProfile,
            )> = None;
            let transition = match &mut self.scene {
                Scene::Menu(menu) => {
                    if menu.current() == crate::menu::MenuScreen::Customize {
                        preview_req = Some((menu.draft_character, menu.draft_visual_profile));
                    }
                    // Keep canvas stable (no black flashing) while DOM menu is shown.
                    draw_menu_canvas_background(self.time);
                    // Secret unlock via keyboard in menu.
                    if is_key_pressed(KeyCode::Key6) || is_key_pressed(KeyCode::Kp6) {
                        menu.handle_sandbox_unlock_digit(6);
                    }
                    if is_key_pressed(KeyCode::Key7) || is_key_pressed(KeyCode::Kp7) {
                        menu.handle_sandbox_unlock_digit(7);
                    }
                    match menu.frame(self.pointer, &mut self.i18n, frame_dt) {
                        Some(MenuAction::Start { slot, save }) => Transition::Start { slot, save },
                        Some(MenuAction::StartSandbox) => Transition::StartSandbox,
                        Some(MenuAction::OpenOverworld) => Transition::None,
                        Some(MenuAction::Resume) => Transition::None,
                        None => Transition::None,
                    }
                }
                Scene::Overworld(session) => {
                    session.i18n = self.i18n;
                    let tr =
                        session.update(frame_dt, (screen_width(), screen_height()), &self.pointer);
                    session.draw(&self.sprites, self.time);
                    tr
                }
                Scene::Game(session) => {
                    session.i18n = self.i18n;
                    session.frame(frame_dt, self.pointer, &self.sprites)
                }
                Scene::MenuOverGame { menu, game } => {
                    game.i18n = self.i18n;
                    let offscreen = Pointer::at(Vec2::new(-10_000.0, -10_000.0));
                    let _ = game.frame(frame_dt, offscreen, &self.sprites);
                    // Pause overlay on the main game canvas only.
                    draw_pause_overlay();
                    if menu.current() == crate::menu::MenuScreen::Customize {
                        let player = game.current.entities.iter().find_map(|e| e.player.clone());
                        preview_req = Some(if let Some(player) = player {
                            (player.character, player.visual_profile)
                        } else {
                            (menu.draft_character, menu.draft_visual_profile)
                        });
                    }
                    match menu.frame(self.pointer, &mut self.i18n, frame_dt) {
                        Some(MenuAction::Start { slot, save }) => Transition::Start { slot, save },
                        Some(MenuAction::StartSandbox) => Transition::StartSandbox,
                        Some(MenuAction::OpenOverworld) => {
                            game.persist(Text::SaveReasonProgress);
                            let save = game.world.store().player(0).and_then(SaveData::from_entity);
                            Transition::Start {
                                slot: game.slot,
                                save,
                            }
                        }
                        Some(MenuAction::Resume) => Transition::Resume,
                        None => Transition::None,
                    }
                }
                Scene::MenuOverOverworld { menu, overworld } => {
                    // Keep overworld visible behind menu, but do not advance it.
                    ui_controller::publish(
                        "menu_over_game",
                        None,
                        Some(menu),
                        self.i18n,
                        None,
                        Some(&menu.bindings),
                    );
                    overworld.draw(&self.sprites, self.time);
                    draw_pause_overlay();
                    if menu.current() == crate::menu::MenuScreen::Customize {
                        preview_req = Some((menu.draft_character, menu.draft_visual_profile));
                    }
                    match menu.frame(self.pointer, &mut self.i18n, frame_dt) {
                        Some(MenuAction::Start { slot, save }) => Transition::Start { slot, save },
                        Some(MenuAction::StartSandbox) => Transition::StartSandbox,
                        Some(MenuAction::OpenOverworld) => {
                            overworld.persist_overworld();
                            Transition::Start {
                                slot: overworld.slot,
                                save: overworld.save,
                            }
                        }
                        Some(MenuAction::Resume) => Transition::Resume,
                        None => Transition::None,
                    }
                }
            };

            if let Some((ch, profile)) = preview_req {
                update_character_preview_bridge(
                    &mut self.character_preview_target,
                    &self.sprites,
                    ch,
                    profile,
                    self.time,
                );
            } else {
                ui_bridge::clear_character_preview();
            }

            self.apply_transition(transition).await;

            // Publish UI state at a reduced rate to avoid JSON/DOM overhead every frame.
            // Menus are stable; HUD cooldowns/bars update smoothly enough at ~15 Hz.
            self.ui_publish_accum += frame_dt;
            if had_ui_actions || self.ui_publish_accum >= (1.0 / 15.0) {
                self.ui_publish_accum = 0.0;
                match &self.scene {
                    Scene::Menu(menu) => ui_controller::publish(
                        "menu",
                        None,
                        Some(menu),
                        self.i18n,
                        None,
                        Some(&menu.bindings),
                    ),
                    Scene::Overworld(session) => ui_controller::publish(
                        "overworld",
                        None,
                        None,
                        self.i18n,
                        None,
                        Some(&session.input.bindings),
                    ),
                    Scene::Game(session) => {
                        let sandbox = if session.is_sandbox {
                            Some(session.sandbox_ui_state())
                        } else {
                            None
                        };
                        ui_controller::publish_with_sandbox(
                            "game",
                            Some(&session.current),
                            None,
                            self.i18n,
                            session.game_toast_text(),
                            Some(&session.input.bindings),
                            sandbox,
                            session.pickup_available(),
                        );
                    }
                    Scene::MenuOverGame { menu, game } => {
                        let sandbox = if game.is_sandbox {
                            Some(game.sandbox_ui_state())
                        } else {
                            None
                        };
                        ui_controller::publish_with_sandbox(
                            "menu_over_game",
                            Some(&game.current),
                            Some(menu),
                            self.i18n,
                            game.game_toast_text(),
                            Some(&game.input.bindings),
                            sandbox,
                            false,
                        );
                    }
                    Scene::MenuOverOverworld { menu, overworld } => {
                        ui_controller::publish(
                            "menu_over_game",
                            None,
                            Some(menu),
                            self.i18n,
                            None,
                            Some(&menu.bindings),
                        );
                        let _ = overworld;
                    }
                }
            }

            // Poll lazy asset/rig downloads without blocking rendering (prevents flashes).
            self.sprites.pump();
            next_frame().await;
        }
    }

    async fn apply_transition(&mut self, transition: Transition) {
        match transition {
            Transition::None => {}
            Transition::Start { slot, save } => {
                // Go to overworld (character state comes from save; overworld state from overworld save).
                ui_bridge::set_overlay_state_json("{}".to_owned());
                if save.is_none() {
                    crate::save::store_overworld_slot(
                        slot,
                        &enzo_core::overworld::OverworldSaveData::default(),
                    );
                }
                match OverworldSession::new(slot, save, self.i18n, self.bindings.clone()).await {
                    Ok(session) => {
                        let music = session.map.metadata.music.clone();
                        self.scene = Scene::Overworld(Box::new(session));
                        ui_bridge::set_audio_music(if music.trim().is_empty() {
                            Some("overworld_theme")
                        } else {
                            Some(music.as_str())
                        });
                    }
                    Err(err) => {
                        if let Scene::Menu(menu) = &mut self.scene {
                            menu.notify(format!("{}: {err}", self.i18n.t(Text::LevelLoadFailed)));
                        }
                    }
                }
            }
            Transition::EnterStage {
                slot,
                save,
                stage_id,
                level_source,
                overworld,
            } => {
                ui_bridge::set_overlay_state_json("{}".to_owned());
                match GameSession::new_for_stage(
                    slot,
                    save,
                    self.sprites.assets.clone(),
                    self.i18n,
                    self.bindings.clone(),
                    stage_id,
                    level_source,
                    overworld,
                ) {
                    Ok(session) => {
                        let music = session.world.level().metadata.music.clone();
                        self.scene = Scene::Game(Box::new(session));
                        ui_bridge::set_audio_music(if music.trim().is_empty() {
                            Some("stage_theme")
                        } else {
                            Some(music.as_str())
                        });
                    }
                    Err(err) => {
                        self.scene = Scene::Menu(Menu::new());
                        if let Scene::Menu(menu) = &mut self.scene {
                            menu.notify(format!("{}: {err}", self.i18n.t(Text::LevelLoadFailed)));
                        }
                    }
                }
            }
            Transition::StartSandbox => {
                ui_bridge::set_overlay_state_json("{}".to_owned());
                ui_bridge::set_audio_music(Some("stage_theme"));
                let appearance = match &self.scene {
                    Scene::MenuOverGame { game, .. } => game
                        .world
                        .store()
                        .player(0)
                        .and_then(|e| e.player().map(|p| (p.character, p.visual_profile))),
                    Scene::Game(game) => game
                        .world
                        .store()
                        .player(0)
                        .and_then(|e| e.player().map(|p| (p.character, p.visual_profile))),
                    Scene::MenuOverOverworld { overworld, .. } => {
                        Some((overworld.character, overworld.profile))
                    }
                    Scene::Overworld(overworld) => Some((overworld.character, overworld.profile)),
                    Scene::Menu(_) => None,
                };
                match GameSession::new_sandbox(
                    self.sprites.assets.clone(),
                    self.i18n,
                    self.bindings.clone(),
                    appearance,
                ) {
                    Ok(session) => {
                        let music = session.world.level().metadata.music.clone();
                        self.scene = Scene::Game(Box::new(session));
                        ui_bridge::set_audio_music(if music.trim().is_empty() {
                            Some("stage_theme")
                        } else {
                            Some(music.as_str())
                        });
                    }
                    Err(err) => match &mut self.scene {
                        Scene::Menu(menu) => {
                            menu.notify(format!("{}: {err}", self.i18n.t(Text::LevelLoadFailed)));
                        }
                        Scene::MenuOverGame { menu, .. } => {
                            menu.notify(format!("{}: {err}", self.i18n.t(Text::LevelLoadFailed)));
                        }
                        Scene::MenuOverOverworld { menu, .. } => {
                            menu.notify(format!("{}: {err}", self.i18n.t(Text::LevelLoadFailed)));
                        }
                        Scene::Game(_) => {}
                        Scene::Overworld(_) => {}
                    },
                }
            }
            Transition::OpenMenu => {
                // Hide all in-game/overworld messages while menu is open.
                ui_bridge::set_overlay_state_json("{}".to_owned());
                match std::mem::replace(&mut self.scene, Scene::Menu(Menu::new())) {
                    Scene::Game(mut game) => {
                        self.bindings = game.input.bindings.clone();
                        let mut menu = Menu::new();
                        menu.bindings = self.bindings.clone();
                        menu.has_background_game = true;
                        menu.background_is_overworld = false;
                        menu.background_is_sandbox = game.is_sandbox;
                        game.paused = true;
                        self.scene = Scene::MenuOverGame { menu, game };
                    }
                    Scene::Overworld(mut overworld) => {
                        self.bindings = overworld.input.bindings.clone();
                        overworld.shown_stage = None;
                        let mut menu = Menu::new();
                        menu.bindings = self.bindings.clone();
                        menu.has_background_game = true;
                        menu.background_is_overworld = true;
                        menu.background_is_sandbox = false;
                        // Character editing is global: show current global draft.
                        overworld.character = menu.draft_character;
                        overworld.profile = menu.draft_visual_profile;
                        self.scene = Scene::MenuOverOverworld { menu, overworld };
                    }
                    other => {
                        self.scene = other;
                    }
                }
            }
            Transition::Resume => {
                match std::mem::replace(&mut self.scene, Scene::Menu(Menu::new())) {
                    Scene::MenuOverGame { mut game, menu } => {
                        self.bindings = menu.bindings.clone();
                        game.input.bindings = self.bindings.clone();
                        game.paused = false;
                        game.i18n = self.i18n;
                        let music = game.world.level().metadata.music.clone();
                        ui_bridge::set_audio_music(if music.trim().is_empty() {
                            Some("stage_theme")
                        } else {
                            Some(music.as_str())
                        });
                        self.scene = Scene::Game(game);
                    }
                    Scene::MenuOverOverworld {
                        mut overworld,
                        menu,
                    } => {
                        self.bindings = menu.bindings.clone();
                        overworld.input.bindings = self.bindings.clone();
                        overworld.i18n = self.i18n;
                        let music = overworld.map.metadata.music.clone();
                        ui_bridge::set_audio_music(if music.trim().is_empty() {
                            Some("overworld_theme")
                        } else {
                            Some(music.as_str())
                        });
                        self.scene = Scene::Overworld(overworld);
                    }
                    other => {
                        self.scene = other;
                    }
                }
            }
        }
    }

    fn apply_controls_action_to(
        bindings: &mut crate::input::KeyBindings,
        action: ui_bridge::UiAction,
    ) -> bool {
        use ui_bridge::UiAction;
        match action {
            UiAction::ControlsResetDefaults => {
                *bindings = crate::input::KeyBindings::default();
                let _ = save::store_keybindings(bindings);
                true
            }
            UiAction::ControlsClearAction { action } => {
                if let Some(input_action) = enzo_core::input::InputAction::from_code(action) {
                    if matches!(
                        input_action,
                        enzo_core::input::InputAction::Six | enzo_core::input::InputAction::Seven
                    ) {
                        return true;
                    }
                    bindings.set_keys(input_action, Vec::new());
                    let _ = save::store_keybindings(bindings);
                }
                true
            }
            UiAction::ControlsSetKey {
                action,
                key_index,
                replace,
            } => {
                if let (Some(input_action), Some((name, _))) = (
                    enzo_core::input::InputAction::from_code(action),
                    crate::input::keycode::supported_key_by_index(key_index),
                ) {
                    if matches!(
                        input_action,
                        enzo_core::input::InputAction::Six | enzo_core::input::InputAction::Seven
                    ) {
                        return true;
                    }
                    if let Some(key) = crate::input::keycode::key_from_name(name) {
                        // A key cannot perform more than one action; an action can have multiple keys.
                        bindings.bind_key_exclusive(input_action, key, replace);
                        // Keep fixed aura farming actions immutable.
                        let defaults = crate::input::KeyBindings::default();
                        bindings.set_keys(
                            enzo_core::input::InputAction::Six,
                            defaults.keys(enzo_core::input::InputAction::Six).to_vec(),
                        );
                        bindings.set_keys(
                            enzo_core::input::InputAction::Seven,
                            defaults.keys(enzo_core::input::InputAction::Seven).to_vec(),
                        );
                        let _ = save::store_keybindings(bindings);
                    }
                }
                true
            }
            _ => false,
        }
    }

    async fn handle_ui_actions(&mut self, actions: Vec<ui_bridge::UiAction>) {
        use ui_bridge::UiAction;
        let mut transition = Transition::None;
        for action in actions {
            // Controls config is menu-only (Options > Controls), but may appear while paused over game.
            match &mut self.scene {
                Scene::Menu(menu) => {
                    if Self::apply_controls_action_to(&mut menu.bindings, action) {
                        self.bindings = menu.bindings.clone();
                        continue;
                    }
                }
                Scene::MenuOverGame { menu, game } => {
                    if Self::apply_controls_action_to(&mut menu.bindings, action) {
                        self.bindings = menu.bindings.clone();
                        game.input.bindings = self.bindings.clone();
                        continue;
                    }
                }
                Scene::MenuOverOverworld { menu, overworld } => {
                    if Self::apply_controls_action_to(&mut menu.bindings, action) {
                        self.bindings = menu.bindings.clone();
                        overworld.input.bindings = self.bindings.clone();
                        continue;
                    }
                }
                Scene::Game(_) => {}
                Scene::Overworld(_) => {}
            }
            match &mut self.scene {
                Scene::Menu(menu) => {
                    if let Some(menu_action) = menu.apply_ui_action(action, &mut self.i18n) {
                        match menu_action {
                            MenuAction::Start { slot, save } => {
                                transition = Transition::Start { slot, save };
                            }
                            MenuAction::StartSandbox => {
                                transition = Transition::StartSandbox;
                            }
                            MenuAction::OpenOverworld => {}
                            MenuAction::Resume => {}
                        }
                    }
                }
                Scene::Game(session) => match action {
                    UiAction::HudAllocate { attribute } => {
                        if let Some(attr) = Attribute::ALL.get(attribute as usize).copied() {
                            session.pending_allocate = Some(attr);
                        }
                    }
                    UiAction::HudRestart => {
                        if session.world.phase() == enzo_core::world::GamePhase::Victory
                            && session.stage_id.is_some()
                        {
                            session.pending_return_overworld = true;
                        } else {
                            session.pending_restart = true;
                        }
                    }
                    UiAction::HudOpenMenu => {
                        session.persist(Text::SaveReasonProgress);
                        transition = Transition::OpenMenu;
                    }
                    UiAction::HudOpenSkills => session.hud.open(crate::hud::WindowId::Skills),
                    action if session.handle_sandbox_action(action) => {}
                    UiAction::LoadoutAssign { slot, skill } => {
                        if let (Some(slot), Some(skill)) = (
                            enzo_core::input::ActionSlot::from_index(slot as usize),
                            enzo_core::skills::SkillId::from_code(skill),
                        ) {
                            let _ = session.world.apply_loadout(
                                0,
                                enzo_core::skills::LoadoutRequest::Assign { slot, skill },
                            );
                        }
                    }
                    UiAction::LoadoutClear { slot } => {
                        if let Some(slot) = enzo_core::input::ActionSlot::from_index(slot as usize)
                        {
                            let _ = session.world.apply_loadout(
                                0,
                                enzo_core::skills::LoadoutRequest::Clear { slot },
                            );
                        }
                    }
                    UiAction::UnequipSlot { slot } => {
                        if let Some(slot) = enzo_core::entities::EquipSlot::from_code(slot) {
                            let _ = session.world.unequip_slot(0, slot);
                        }
                    }
                    UiAction::SetPlayableCharacter { character } => {
                        if let Some(c) =
                            enzo_core::entities::PlayableCharacter::from_code(character)
                        {
                            let _ = session.world.set_playable_character(0, c);
                            let profile = enzo_core::entities::VisualProfile::default_for(c);
                            let _ = session.world.set_visual_profile(0, profile);
                            let _ = save::store_draft_character(c);
                            let _ = save::store_draft_visual_profile(profile);
                        }
                    }
                    UiAction::SetVisualProfileField { field, value } => {
                        if let Some(entity) = session.world.store().player(0) {
                            if let Some(player) = entity.player() {
                                let profile = player.visual_profile.with_field(field, value);
                                let _ = session.world.set_visual_profile(0, profile);
                                let _ = save::store_draft_visual_profile(profile);
                            }
                        }
                    }
                    UiAction::SetScreenShake { percent } => {
                        let percent = percent.min(100);
                        let _ = save::store_screen_shake_percent(percent);
                        session.camera.set_shake_intensity(percent as f32 / 100.0);
                    }
                    UiAction::SetMusicVolume { percent } => {
                        let v = (percent.min(100) as f32) / 100.0;
                        let _ = save::store_music_volume(v);
                        ui_bridge::set_audio_volumes(v, save::load_sfx_volume());
                    }
                    UiAction::SetSfxVolume { percent } => {
                        let v = (percent.min(100) as f32) / 100.0;
                        let _ = save::store_sfx_volume(v);
                        ui_bridge::set_audio_volumes(save::load_music_volume(), v);
                    }
                    _ => {}
                },
                Scene::MenuOverGame { menu, game } => match action {
                    UiAction::HudAllocate { attribute } => {
                        if let Some(attr) = Attribute::ALL.get(attribute as usize).copied() {
                            game.pending_allocate = Some(attr);
                        }
                    }
                    UiAction::HudRestart => {
                        if game.world.phase() == enzo_core::world::GamePhase::Victory
                            && game.stage_id.is_some()
                        {
                            game.pending_return_overworld = true;
                        } else {
                            game.pending_restart = true;
                        }
                        transition = Transition::Resume;
                    }
                    action if game.handle_sandbox_action(action) => {}
                    UiAction::HudOpenSkills => game.hud.open(crate::hud::WindowId::Skills),
                    UiAction::LoadoutAssign { slot, skill } => {
                        if let (Some(slot), Some(skill)) = (
                            enzo_core::input::ActionSlot::from_index(slot as usize),
                            enzo_core::skills::SkillId::from_code(skill),
                        ) {
                            let _ = game.world.apply_loadout(
                                0,
                                enzo_core::skills::LoadoutRequest::Assign { slot, skill },
                            );
                        }
                    }
                    UiAction::LoadoutClear { slot } => {
                        if let Some(slot) = enzo_core::input::ActionSlot::from_index(slot as usize)
                        {
                            let _ = game.world.apply_loadout(
                                0,
                                enzo_core::skills::LoadoutRequest::Clear { slot },
                            );
                        }
                    }
                    UiAction::UnequipSlot { slot } => {
                        if let Some(slot) = enzo_core::entities::EquipSlot::from_code(slot) {
                            let _ = game.world.unequip_slot(0, slot);
                        }
                    }
                    UiAction::SetPlayableCharacter { character } => {
                        if let Some(c) =
                            enzo_core::entities::PlayableCharacter::from_code(character)
                        {
                            let _ = game.world.set_playable_character(0, c);
                            let profile = enzo_core::entities::VisualProfile::default_for(c);
                            let _ = game.world.set_visual_profile(0, profile);
                            game.world.write_snapshot(&mut game.current);
                            menu.draft_character = c;
                            menu.draft_visual_profile = profile;
                            let _ = save::store_draft_character(c);
                            let _ = save::store_draft_visual_profile(profile);
                        }
                    }
                    UiAction::SetVisualProfileField { field, value } => {
                        if let Some(entity) = game.world.store().player(0) {
                            if let Some(player) = entity.player() {
                                let profile = player.visual_profile.with_field(field, value);
                                let _ = game.world.set_visual_profile(0, profile);
                                game.world.write_snapshot(&mut game.current);
                                menu.draft_visual_profile = profile;
                                let _ = save::store_draft_visual_profile(profile);
                            }
                        }
                    }
                    UiAction::SetScreenShake { percent } => {
                        let percent = percent.min(100);
                        let _ = save::store_screen_shake_percent(percent);
                        game.camera.set_shake_intensity(percent as f32 / 100.0);
                    }
                    UiAction::SetMusicVolume { percent } => {
                        let v = (percent.min(100) as f32) / 100.0;
                        let _ = save::store_music_volume(v);
                        ui_bridge::set_audio_volumes(v, save::load_sfx_volume());
                    }
                    UiAction::SetSfxVolume { percent } => {
                        let v = (percent.min(100) as f32) / 100.0;
                        let _ = save::store_sfx_volume(v);
                        ui_bridge::set_audio_volumes(save::load_music_volume(), v);
                    }
                    _ => {
                        if let Some(menu_action) = menu.apply_ui_action(action, &mut self.i18n) {
                            match menu_action {
                                MenuAction::Start { slot, save } => {
                                    transition = Transition::Start { slot, save };
                                }
                                MenuAction::StartSandbox => transition = Transition::StartSandbox,
                                MenuAction::OpenOverworld => {
                                    game.persist(Text::SaveReasonProgress);
                                    let save = game
                                        .world
                                        .store()
                                        .player(0)
                                        .and_then(SaveData::from_entity);
                                    transition = Transition::Start {
                                        slot: game.slot,
                                        save,
                                    };
                                }
                                MenuAction::Resume => transition = Transition::Resume,
                            }
                        }
                    }
                },
                Scene::MenuOverOverworld { menu, overworld } => match action {
                    UiAction::SetPlayableCharacter { character } => {
                        if let Some(c) =
                            enzo_core::entities::PlayableCharacter::from_code(character)
                        {
                            let profile = enzo_core::entities::VisualProfile::default_for(c);
                            overworld.character = c;
                            overworld.profile = profile;
                            menu.draft_character = c;
                            menu.draft_visual_profile = profile;
                            let _ = save::store_draft_character(c);
                            let _ = save::store_draft_visual_profile(profile);
                        }
                    }
                    UiAction::SetVisualProfileField { field, value } => {
                        let profile = overworld.profile.with_field(field, value);
                        overworld.profile = profile;
                        menu.draft_visual_profile = profile;
                        let _ = save::store_draft_visual_profile(profile);
                    }
                    _ => {
                        if let Some(menu_action) = menu.apply_ui_action(action, &mut self.i18n) {
                            match menu_action {
                                MenuAction::Start { slot, save } => {
                                    transition = Transition::Start { slot, save };
                                }
                                MenuAction::StartSandbox => transition = Transition::StartSandbox,
                                MenuAction::OpenOverworld => {
                                    overworld.persist_overworld();
                                    transition = Transition::Start {
                                        slot: overworld.slot,
                                        save: overworld.save,
                                    };
                                }
                                MenuAction::Resume => transition = Transition::Resume,
                            }
                        }
                    }
                },
                Scene::Overworld(session) => match action {
                    UiAction::HudOpenMenu => {
                        session.persist_overworld();
                        transition = Transition::OpenMenu;
                    }
                    UiAction::OverworldEnterStage => {
                        if let Some(tr) = session.enter_current_stage() {
                            // apply_transition will handle it after loop
                            // store as transition by replacing scene later via direct return path
                            // simplest: set a flag by using transition
                            transition = tr;
                        }
                    }
                    _ => {}
                },
            }
            if !matches!(transition, Transition::None) {
                break;
            }
        }

        if let Scene::MenuOverGame { game, .. } = &mut self.scene {
            game.i18n = self.i18n;
        }

        self.apply_transition(transition).await;
    }
}

#[derive(Clone, Copy, Debug)]
struct SandboxToolState {
    tab: u8,        // 0 character, 1 blocks, 2 enemies, 3 items, 4 levels
    block_mode: u8, // 0 place, 1 remove
    selected_block: u8,
    selected_enemy: u8,
    selected_item: u8,
    selected_level: u8,
}

impl Default for SandboxToolState {
    fn default() -> Self {
        Self {
            tab: 0,
            block_mode: 0,
            selected_block: enzo_core::map::BlockId::Block as u8,
            selected_enemy: 0,
            selected_item: enzo_core::entities::ItemKind::FlyingCape.code(),
            selected_level: 0,
        }
    }
}

/// Gameplay screen-shake reasons. Centralizes shake magnitudes so the
/// configurable screen-shake intensity applies consistently to all sources.
#[derive(Clone, Copy, Debug)]
enum ScreenShakeEvent {
    SkillHit { heavy: bool },
    SkillActivated { skill: enzo_core::skills::SkillId },
    ProjectileSpawned,
    ProjectileBlocked,
    PlayerDamaged,
    EnemyKilled,
    LevelChanged,
    PlayerDied,
    Victory,
}

impl ScreenShakeEvent {
    /// Screen shake for a successful skill activation.
    ///
    /// `GameEvent::SkillActivated` is emitted by core only after aura/cooldown
    /// checks pass, so this is only used for activations that actually happened.
    fn for_successful_activation(skill: enzo_core::skills::SkillId) -> Option<Self> {
        match skill {
            enzo_core::skills::SkillId::Shout => Some(Self::SkillActivated { skill }),
            _ => None,
        }
    }

    fn amount(self) -> f32 {
        match self {
            Self::SkillHit { heavy: true } => 4.0,
            Self::SkillHit { heavy: false } => 2.0,
            Self::SkillActivated { skill } => match skill {
                enzo_core::skills::SkillId::Shout => 2.5,
                _ => 0.0,
            },
            Self::ProjectileSpawned | Self::ProjectileBlocked | Self::EnemyKilled => 1.5,
            Self::PlayerDamaged => 5.0,
            Self::LevelChanged => 2.0,
            Self::PlayerDied => 9.0,
            Self::Victory => 4.0,
        }
    }
}

struct OverworldSession {
    slot: usize,
    save: Option<SaveData>,
    overworld_save: enzo_core::overworld::OverworldSaveData,
    map: enzo_core::overworld::OverworldMap,
    state: enzo_core::overworld::OverworldState,
    draw_pos: Vec2,
    cam_center: Vec2,
    facing_left: bool,
    input: InputState,
    i18n: I18n,
    character: enzo_core::entities::PlayableCharacter,
    profile: enzo_core::entities::VisualProfile,
    shown_stage: Option<String>,
    // base sheets (variants in one image)
    tex_grass: Option<Texture2D>,
    tex_sand: Option<Texture2D>,
    tex_street: Option<Texture2D>,
    tex_water: Option<Texture2D>,
    tex_dirt: Option<Texture2D>,
    tex_stone: Option<Texture2D>,
    tex_mountain: Option<Texture2D>,
    // overlay sheets
    tex_path: Option<Texture2D>,
    tex_tree: Option<Texture2D>,
    tex_palm: Option<Texture2D>,
    tex_rock: Option<Texture2D>,
    tex_house: Option<Texture2D>,
    tex_stage: Option<Texture2D>,
    background: crate::render::Background,
}

impl OverworldSession {
    async fn new(
        slot: usize,
        save: Option<SaveData>,
        i18n: I18n,
        bindings: crate::input::KeyBindings,
    ) -> Result<Self, String> {
        let map = enzo_core::overworld::OverworldMap::parse(enzo_core::overworld::WORLD_1)
            .map_err(|e| e.to_string())?;
        let mut overworld_save = crate::save::load_overworld_slot(slot);
        let mut cursor = (
            overworld_save.cursor_col as usize,
            overworld_save.cursor_row as usize,
        );
        if cursor.0 >= map.width()
            || cursor.1 >= map.height()
            || !map.def_at(cursor.0, cursor.1).walkable
        {
            cursor = map.start;
        }
        let mut state = enzo_core::overworld::OverworldState::new("world1", cursor);
        for id in &overworld_save.cleared_stages {
            state.mark_cleared(id);
        }
        overworld_save.cursor_col = cursor.0 as u16;
        overworld_save.cursor_row = cursor.1 as u16;

        async fn load_tex(path: &str) -> Option<Texture2D> {
            let tex = load_texture(path).await.ok()?;
            tex.set_filter(FilterMode::Nearest);
            Some(tex)
        }

        // Character customization is global (not per-save).
        let character = save::load_draft_character();
        let profile = save::load_draft_visual_profile(character);

        let ts = 64.0f32;
        let draw_pos = vec2(
            cursor.0 as f32 * ts + ts * 0.5,
            cursor.1 as f32 * ts + ts * 0.5,
        );
        ui_bridge::set_overlay_state_json("{}".to_owned());
        let b = |name: &str| format!("assets/tiles/{name}/sheet.png");
        Ok(Self {
            slot,
            save,
            overworld_save,
            map,
            state,
            draw_pos,
            cam_center: draw_pos,
            facing_left: false,
            input: InputState::with_bindings(bindings),
            i18n,
            character,
            profile,
            shown_stage: None,
            tex_grass: load_tex(&b("grass")).await,
            tex_sand: load_tex(&b("sand")).await,
            tex_street: load_tex(&b("street")).await,
            tex_water: load_tex(&b("water")).await,
            tex_dirt: load_tex(&b("dirt")).await,
            tex_stone: load_tex(&b("stone")).await,
            tex_mountain: load_tex(&b("mountain")).await,
            tex_path: load_tex(&b("path")).await,
            tex_tree: load_tex(&b("tree")).await,
            tex_palm: load_tex(&b("palm")).await,
            tex_rock: load_tex(&b("rock")).await,
            tex_house: load_tex(&b("house")).await,
            tex_stage: load_tex(&b("stage")).await,
            background: crate::render::Background::from_metadata(
                &enzo_core::map::BackgroundMetadata {
                    kind: "ocean".to_owned(),
                },
            ),
        })
    }

    fn persist_overworld(&self) {
        let mut data = self.overworld_save.clone();
        data.cursor_col = self.state.cursor.0 as u16;
        data.cursor_row = self.state.cursor.1 as u16;
        data.cleared_stages = self.state.cleared_stages.iter().cloned().collect();
        crate::save::store_overworld_slot(self.slot, &data);
    }

    fn sync_stage_flash(&mut self) {
        let stage = self.state.can_enter(&self.map).cloned();
        let stage_id = stage.as_ref().map(|s| s.id.clone());
        if stage_id != self.shown_stage {
            self.shown_stage = stage_id.clone();
        }

        // Publish flash overlay (same DOM flash system as in-level messages).
        let flash = if let Some(stage) = stage {
            let title = if self.i18n.language().code() == "en" {
                format!("Stage {}", stage.name)
            } else {
                format!("Fase {}", stage.name)
            };
            let level_name = enzo_core::levels::level_by_source(&stage.level)
                .and_then(|src| enzo_core::map::Level::parse(src).ok())
                .map(|l| l.metadata.name.clone())
                .filter(|n| !n.trim().is_empty());
            let text = if !stage.description.trim().is_empty() {
                stage.description.clone()
            } else if let Some(name) = level_name {
                name
            } else {
                stage.id.clone()
            };
            let enter = if self.i18n.language().code() == "en" {
                "Enter"
            } else {
                "Entrar"
            };
            serde_json::json!([{
                "id": 1u32,
                "title": title,
                "text": text,
                "actions": [{"id":"enter_stage","label": enter, "action":"enter_stage"}],
                "dismissible": false,
                "age": 0.0,
                "ttl": 0.0
            }])
        } else {
            serde_json::json!([])
        };
        let overlay = serde_json::json!({
            "canvas_w": screen_width(),
            "canvas_h": screen_height(),
            "floating": [],
            "conversations": [],
            "flash": flash
        });
        ui_bridge::set_overlay_state_json(overlay.to_string());
    }

    fn enter_current_stage(&self) -> Option<Transition> {
        let stage = self.state.can_enter(&self.map)?.clone();
        let mut ow = self.overworld_save.clone();
        ow.cursor_col = self.state.cursor.0 as u16;
        ow.cursor_row = self.state.cursor.1 as u16;
        ow.last_stage = Some(stage.id.clone());
        crate::save::store_overworld_slot(self.slot, &ow);
        ui_bridge::set_overlay_state_json("{}".to_owned());
        Some(Transition::EnterStage {
            slot: self.slot,
            save: self.save,
            stage_id: stage.id.clone(),
            level_source: stage.level.clone(),
            overworld: ow,
        })
    }

    fn update(&mut self, frame_dt: f32, _screen: (f32, f32), pointer: &Pointer) -> Transition {
        let actions = ui_bridge::drain_ui_actions();
        for action in actions {
            match action {
                ui_bridge::UiAction::HudOpenMenu => {
                    ui_bridge::set_overlay_state_json("{}".to_owned());
                    self.shown_stage = None;
                    return Transition::OpenMenu;
                }
                ui_bridge::UiAction::OverworldEnterStage => {
                    if let Some(tr) = self.enter_current_stage() {
                        return tr;
                    }
                }
                _ => {}
            }
        }

        self.input.poll();
        let cmd = self.input.take_command();

        // click/tap: walk to any passable tile.
        if pointer.pressed {
            let pos = pointer.pos;
            let origin = self.map_origin();
            let ts = self.tile_size();
            let tx = ((pos.x - origin.x) / ts).floor() as i32;
            let ty = ((pos.y - origin.y) / ts).floor() as i32;
            if tx >= 0 && ty >= 0 {
                let target = (tx as usize, ty as usize);
                if self
                    .map
                    .is_walkable(target.0, target.1, &self.state.cleared_stages)
                {
                    self.state.set_path_to(target, &self.map);
                }
            }
        }

        // Smooth movement: advance cursor target when render position is close.
        let ts = self.tile_size();
        let target_pos = vec2(
            self.state.cursor.0 as f32 * ts + ts * 0.5,
            self.state.cursor.1 as f32 * ts + ts * 0.5,
        );
        let to_target = target_pos - self.draw_pos;
        let dist = to_target.length();
        let speed = 180.0;
        if dist > 0.5 {
            let step = (speed * frame_dt).min(dist);
            let delta = to_target / dist * step;
            if delta.x.abs() > 0.01 {
                self.facing_left = delta.x < 0.0;
            }
            self.draw_pos += delta;
        } else {
            self.draw_pos = target_pos;
            if cmd.move_x != 0 || cmd.move_y != 0 {
                let (dx, dy) = if cmd.move_x != 0 {
                    (cmd.move_x as i32, 0)
                } else {
                    (0, if cmd.move_y > 0 { 1 } else { -1 })
                };
                let before = self.state.cursor;
                if self.state.try_step(dx, dy, &self.map) {
                    if self.state.cursor.0 < before.0 {
                        self.facing_left = true;
                    }
                    if self.state.cursor.0 > before.0 {
                        self.facing_left = false;
                    }
                }
            } else if !self.state.pending_path.is_empty() {
                let before = self.state.cursor;
                self.state.step_toward(&self.map);
                if self.state.cursor.0 < before.0 {
                    self.facing_left = true;
                }
                if self.state.cursor.0 > before.0 {
                    self.facing_left = false;
                }
            }
        }

        let interact =
            cmd.interact || cmd.slots[enzo_core::input::ActionSlot::Slot1.index()].pressed;
        if interact {
            if let Some(tr) = self.enter_current_stage() {
                return tr;
            }
        }

        self.update_camera(frame_dt);
        self.sync_stage_flash();
        self.persist_overworld();
        Transition::None
    }

    fn tile_size(&self) -> f32 {
        64.0
    }

    fn update_camera(&mut self, dt: f32) {
        let ts = self.tile_size();
        let map_w = self.map.width() as f32 * ts;
        let map_h = self.map.height() as f32 * ts;
        let view_w = screen_width();
        let view_h = screen_height();
        let target = self.draw_pos;
        let t = (8.0 * dt).min(1.0);
        self.cam_center += (target - self.cam_center) * t;

        let half_w = view_w * 0.5;
        let half_h = view_h * 0.5;
        self.cam_center.x = if map_w <= view_w {
            map_w * 0.5
        } else {
            self.cam_center.x.clamp(half_w, map_w - half_w)
        };
        self.cam_center.y = if map_h <= view_h {
            map_h * 0.5
        } else {
            self.cam_center.y.clamp(half_h, map_h - half_h)
        };
    }

    fn map_origin(&self) -> Vec2 {
        let ts = self.tile_size();
        let map_w = self.map.width() as f32 * ts;
        let map_h = self.map.height() as f32 * ts;
        let view_w = screen_width();
        let view_h = screen_height();
        let mut cam = self.cam_center;
        let half_w = view_w * 0.5;
        let half_h = view_h * 0.5;
        cam.x = if map_w <= view_w {
            map_w * 0.5
        } else {
            cam.x.clamp(half_w, map_w - half_w)
        };
        cam.y = if map_h <= view_h {
            map_h * 0.5
        } else {
            cam.y.clamp(half_h, map_h - half_h)
        };
        vec2(view_w * 0.5 - cam.x, view_h * 0.5 - cam.y)
    }

    fn draw_tex(&self, tex: &Option<Texture2D>, x: f32, y: f32, w: f32, h: f32) -> bool {
        if let Some(tex) = tex {
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    dest_size: Some(vec2(w, h)),
                    ..Default::default()
                },
            );
            true
        } else {
            false
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_sheet(
        &self,
        tex: &Option<Texture2D>,
        index: usize,
        cols: usize,
        tile: f32,
        x: f32,
        y: f32,
        w: f32,
        h: f32,
    ) -> bool {
        if let Some(tex) = tex {
            let col = (index % cols) as f32;
            let row = (index / cols) as f32;
            draw_texture_ex(
                tex,
                x,
                y,
                WHITE,
                DrawTextureParams {
                    source: Some(Rect::new(col * tile, row * tile, tile, tile)),
                    dest_size: Some(vec2(w, h)),
                    ..Default::default()
                },
            );
            true
        } else {
            false
        }
    }

    fn path_mask(&self, x: usize, y: usize) -> usize {
        use enzo_core::overworld::OverworldTileId::{House, Path, Stage};
        let connects = |xx: i32, yy: i32| -> bool {
            if xx < 0 || yy < 0 {
                return false;
            }
            let (ux, uy) = (xx as usize, yy as usize);
            if ux >= self.map.width() || uy >= self.map.height() {
                return false;
            }
            let o = self.map.overlay_tile(ux, uy);
            let t = self.map.top_tile(ux, uy);
            matches!(o, Path | Stage | House)
                || matches!(t, Path | Stage | House)
                || self.map.is_spawn_point(ux, uy)
        };
        let mut m = 0usize;
        if connects(x as i32, y as i32 - 1) {
            m |= 1;
        }
        if connects(x as i32 + 1, y as i32) {
            m |= 2;
        }
        if connects(x as i32, y as i32 + 1) {
            m |= 4;
        }
        if connects(x as i32 - 1, y as i32) {
            m |= 8;
        }
        m
    }

    fn draw(&self, sprites: &Sprites, time: f32) {
        clear_background(Color::from_rgba(86, 168, 235, 255));
        let mut cam = crate::camera::GameCamera::new();
        cam.resize(vec2(screen_width(), screen_height()));
        cam.center = vec2(screen_width() * 0.5, screen_height() * 0.5);
        crate::render::draw_background(&self.background, &cam, time);

        let origin = self.map_origin();
        let ts = self.tile_size();
        // Base layer
        for y in 0..self.map.height() {
            for x in 0..self.map.width() {
                let px = origin.x + x as f32 * ts;
                let py = origin.y + y as f32 * ts;
                let id = self.map.base_tile(x, y);
                if id == enzo_core::overworld::OverworldTileId::Empty {
                    continue;
                }
                let drawn = match id {
                    enzo_core::overworld::OverworldTileId::Grass => {
                        self.draw_tex(&self.tex_grass, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Sand => {
                        self.draw_tex(&self.tex_sand, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Street => {
                        self.draw_tex(&self.tex_street, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Water => {
                        let frame = ((time * 3.0) as usize) % 4;
                        self.draw_sheet(&self.tex_water, frame, 4, 32.0, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Dirt => {
                        self.draw_tex(&self.tex_dirt, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Stone => {
                        self.draw_tex(&self.tex_stone, px, py, ts, ts)
                    }
                    enzo_core::overworld::OverworldTileId::Mountain => {
                        self.draw_tex(&self.tex_mountain, px, py, ts, ts)
                    }
                    _ => false,
                };
                if !drawn {
                    let color = match id {
                        enzo_core::overworld::OverworldTileId::Grass => {
                            Color::from_rgba(86, 170, 72, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Sand => {
                            Color::from_rgba(232, 212, 138, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Street => {
                            Color::from_rgba(170, 170, 170, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Water => {
                            Color::from_rgba(72, 140, 220, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Dirt => {
                            Color::from_rgba(150, 102, 58, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Stone => {
                            Color::from_rgba(140, 140, 140, 255)
                        }
                        enzo_core::overworld::OverworldTileId::Mountain => {
                            Color::from_rgba(120, 110, 100, 255)
                        }
                        _ => Color::from_rgba(0, 0, 0, 0),
                    };
                    draw_rectangle(px, py, ts, ts, color);
                }
            }
        }

        // Overlay layer
        for y in 0..self.map.height() {
            for x in 0..self.map.width() {
                let px = origin.x + x as f32 * ts;
                let py = origin.y + y as f32 * ts;
                let id = self.map.overlay_tile(x, y);
                if id != enzo_core::overworld::OverworldTileId::Empty {
                    match id {
                        enzo_core::overworld::OverworldTileId::Path => {
                            let mask = self.path_mask(x, y);
                            if !self.draw_sheet(&self.tex_path, mask, 4, 32.0, px, py, ts, ts) {
                                draw_rectangle(
                                    px + 8.0,
                                    py + 8.0,
                                    16.0,
                                    16.0,
                                    Color::from_rgba(220, 190, 120, 255),
                                );
                            }
                        }
                        enzo_core::overworld::OverworldTileId::Tree => {
                            let _ = self.draw_tex(&self.tex_tree, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Palm => {
                            let _ = self.draw_tex(&self.tex_palm, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Rock => {
                            let _ = self.draw_tex(&self.tex_rock, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::House => {
                            let _ = self.draw_tex(&self.tex_house, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Stage => {
                            let mask = self.path_mask(x, y);
                            let _ = self.draw_sheet(&self.tex_path, mask, 4, 32.0, px, py, ts, ts);
                            if let Some(stage) = self.map.stage_at(x, y) {
                                let cleared = self.state.is_cleared(&stage.id);
                                let idx = if cleared { 1 } else { 0 };
                                if !self.draw_sheet(&self.tex_stage, idx, 2, 32.0, px, py, ts, ts) {
                                    let color = if cleared {
                                        Color::from_rgba(70, 210, 90, 255)
                                    } else {
                                        Color::from_rgba(240, 200, 80, 255)
                                    };
                                    draw_rectangle(px + 4.0, py + 4.0, 24.0, 24.0, color);
                                }
                            }
                        }
                        enzo_core::overworld::OverworldTileId::Mountain => {
                            let _ = self.draw_tex(&self.tex_mountain, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Stone => {
                            let _ = self.draw_tex(&self.tex_stone, px, py, ts, ts);
                        }
                        _ => {}
                    }
                }

                // Top overlay (stacked overlay)
                let top = self.map.top_tile(x, y);
                if top != enzo_core::overworld::OverworldTileId::Empty {
                    match top {
                        enzo_core::overworld::OverworldTileId::Tree => {
                            let _ = self.draw_tex(&self.tex_tree, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Palm => {
                            let _ = self.draw_tex(&self.tex_palm, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Rock => {
                            let _ = self.draw_tex(&self.tex_rock, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::House => {
                            let _ = self.draw_tex(&self.tex_house, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Mountain => {
                            let _ = self.draw_tex(&self.tex_mountain, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Stone => {
                            let _ = self.draw_tex(&self.tex_stone, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Path => {
                            let mask = self.path_mask(x, y);
                            let _ = self.draw_sheet(&self.tex_path, mask, 4, 32.0, px, py, ts, ts);
                        }
                        enzo_core::overworld::OverworldTileId::Stage => {
                            if let Some(stage) = self.map.stage_at(x, y) {
                                let cleared = self.state.is_cleared(&stage.id);
                                let idx = if cleared { 1 } else { 0 };
                                if !self.draw_sheet(&self.tex_stage, idx, 2, 32.0, px, py, ts, ts) {
                                    let color = if cleared {
                                        Color::from_rgba(70, 210, 90, 255)
                                    } else {
                                        Color::from_rgba(240, 200, 80, 255)
                                    };
                                    draw_rectangle(px + 4.0, py + 4.0, 24.0, 24.0, color);
                                }
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        let ts = self.tile_size();
        let bob = (time * 4.0).sin() * 1.5;
        let foot = vec2(
            origin.x + self.draw_pos.x,
            origin.y + self.draw_pos.y + ts * 0.45 + bob,
        );
        let moving = (self.draw_pos
            - vec2(
                self.state.cursor.0 as f32 * ts + ts * 0.5,
                self.state.cursor.1 as f32 * ts + ts * 0.5,
            ))
        .length()
            > 1.0;
        let clip = if moving { "walk" } else { "idle" };
        match self.character {
            enzo_core::entities::PlayableCharacter::Enzo => {
                sprites.draw_enzo_rig(
                    clip,
                    time,
                    foot,
                    self.facing_left,
                    WHITE,
                    self.profile,
                    false,
                    0.0,
                    1,
                    0.0,
                );
            }
            enzo_core::entities::PlayableCharacter::Valentina => {
                sprites.draw_valentina_rig(
                    clip,
                    time,
                    foot,
                    self.facing_left,
                    WHITE,
                    self.profile,
                    false,
                    0.0,
                    1,
                    0.0,
                );
            }
        }
    }
}

struct GameSession {
    slot: usize,
    world: World,
    tiles: TileRenderer,
    background: Background,
    camera: GameCamera,
    effects: Effects,
    messages: crate::messages::MessageStore,
    input: InputState,
    hud: Hud,
    i18n: I18n,
    previous: WorldSnapshot,
    current: WorldSnapshot,
    last_command: PlayerCommand,
    accumulator: f32,
    hint_timer: f32,
    save_toast: Option<(String, f32)>,
    time: f32,
    /// Ações de UI acumuladas para o próximo tick.
    pending_allocate: Option<Attribute>,
    pending_restart: bool,
    pending_return_overworld: bool,
    paused: bool,
    is_sandbox: bool,
    stage_id: Option<String>,
    overworld_save: Option<enzo_core::overworld::OverworldSaveData>,
    sandbox_tool: SandboxToolState,
    pickup_prompt_id: Option<u32>,
    pickup_prompt_text: Option<String>,
    assets: crate::assets::AssetStore,
}

impl GameSession {
    fn resolve_level_source(level_source: &str) -> &'static str {
        enzo_core::levels::level_by_source(level_source).unwrap_or(LEVEL_1)
    }

    #[allow(clippy::too_many_arguments)]
    fn new_for_stage(
        slot: usize,
        save: Option<SaveData>,
        assets: crate::assets::AssetStore,
        i18n: I18n,
        bindings: crate::input::KeyBindings,
        stage_id: String,
        level_source: String,
        overworld_save: enzo_core::overworld::OverworldSaveData,
    ) -> Result<Self, LevelError> {
        let mut world = World::new(Self::resolve_level_source(&level_source))?;
        if let Some(data) = save {
            world.load_save(&data);
        }
        // Character customization is global (not per-save).
        let dc = save::load_draft_character();
        let dp = save::load_draft_visual_profile(dc);
        let _ = world.set_playable_character(0, dc);
        let _ = world.set_visual_profile(0, dp);
        // Stage start verifier: remove blocked/unavailable skills from slots.
        world.sanitize_player_loadouts();
        let mut session = Self::from_world(slot, world, assets, i18n, bindings, false)?;
        session.stage_id = Some(stage_id);
        session.overworld_save = Some(overworld_save);
        Ok(session)
    }

    fn new_sandbox(
        assets: crate::assets::AssetStore,
        i18n: I18n,
        bindings: crate::input::KeyBindings,
        appearance: Option<(
            enzo_core::entities::PlayableCharacter,
            enzo_core::entities::VisualProfile,
        )>,
    ) -> Result<Self, LevelError> {
        let mut world = World::new_sandbox(enzo_core::levels::SANDBOX_LEVEL)?;
        // Keep character appearance consistent with the current game context when available.
        let (dc, dp) = appearance.unwrap_or_else(|| {
            let dc = save::load_draft_character();
            let dp = save::load_draft_visual_profile(dc);
            (dc, dp)
        });
        let _ = world.set_playable_character(0, dc);
        let _ = world.set_visual_profile(0, dp);
        world.sanitize_player_loadouts();
        Self::from_world(0, world, assets, i18n, bindings, true)
    }

    fn from_world(
        slot: usize,
        world: World,
        assets: crate::assets::AssetStore,
        i18n: I18n,
        bindings: crate::input::KeyBindings,
        is_sandbox: bool,
    ) -> Result<Self, LevelError> {
        let tiles = TileRenderer::new(world.level(), assets.clone());
        let background = Background::from_metadata(&world.level().metadata.background);
        let current = world.snapshot();
        let mut camera = GameCamera::new();
        camera.set_shake_intensity(crate::save::load_screen_shake_percent() as f32 / 100.0);
        camera.resize(vec2(screen_width(), screen_height()));
        camera.update(0.0, &current, &current, 0.0);

        Ok(Self {
            slot,
            world,
            tiles,
            background,
            camera,
            effects: Effects::new(),
            messages: crate::messages::MessageStore::new(),
            input: InputState::with_bindings(bindings),
            hud: Hud::new(),
            i18n,
            previous: current.clone(),
            current,
            last_command: PlayerCommand::none(),
            accumulator: 0.0,
            hint_timer: HINT_TIME,
            save_toast: None,
            time: 0.0,
            pending_allocate: None,
            pending_restart: false,
            pending_return_overworld: false,
            paused: false,
            is_sandbox,
            stage_id: None,
            overworld_save: None,
            sandbox_tool: SandboxToolState::default(),
            pickup_prompt_id: None,
            pickup_prompt_text: None,
            assets,
        })
    }

    fn sandbox_ui_state(&self) -> ui_controller::UiSandboxState {
        let mut state = ui_controller::default_sandbox_ui_state();
        state.tab = self.sandbox_tool.tab;
        state.block_mode = self.sandbox_tool.block_mode;
        state.selected_block = self.sandbox_tool.selected_block;
        state.selected_enemy = self.sandbox_tool.selected_enemy;
        state.selected_item = self.sandbox_tool.selected_item;
        state.selected_level = self.sandbox_tool.selected_level;
        state
    }

    fn screen_to_world(&self, screen_x: f32, screen_y: f32) -> Vec2 {
        // `screen_x/y` are normalized canvas coordinates in [0, 1].
        // Map them directly to the rendered world view rect for accurate placement.
        let view = self.camera.effective_view_rect();
        let nx = screen_x.clamp(0.0, 1.0);
        let ny = screen_y.clamp(0.0, 1.0);
        vec2(view.x + nx * view.w, view.y + ny * view.h)
    }

    fn handle_sandbox_action(&mut self, action: ui_bridge::UiAction) -> bool {
        if !self.is_sandbox {
            return false;
        }
        use ui_bridge::UiAction;
        match action {
            UiAction::SandboxToggleSigma => {
                let current = self
                    .world
                    .store()
                    .player(0)
                    .and_then(|e| e.player().map(|p| p.sigma.is_active()))
                    .unwrap_or(false);
                let _ = self.world.sandbox_set_sigma_mode(0, !current);
                true
            }
            UiAction::SandboxGrantLevels { levels } => {
                let _ = self
                    .world
                    .sandbox_debug_grant_levels(0, levels.max(1) as u32);
                true
            }
            UiAction::SandboxSetLevel { level } => {
                let _ = self.world.sandbox_debug_set_level(0, level.max(1) as u32);
                true
            }
            UiAction::SandboxResetAttrs => {
                let _ = self.world.sandbox_debug_reset_attributes(0);
                true
            }
            UiAction::SandboxDie => {
                let _ = self.world.sandbox_debug_die(0);
                true
            }
            UiAction::SandboxReset => {
                let _ = self.world.sandbox_reset();
                // Reset tool selection to defaults but keep current tab.
                self.sandbox_tool.selected_block = enzo_core::map::BlockId::Block as u8;
                self.sandbox_tool.block_mode = 0;
                self.tiles = TileRenderer::new(self.world.level(), self.assets.clone());
                self.background =
                    Background::from_metadata(&self.world.level().metadata.background);
                self.previous = self.world.snapshot();
                self.current = self.previous.clone();
                self.effects.clear();
                self.camera.reset();
                true
            }
            UiAction::SandboxSetTab { tab } => {
                self.sandbox_tool.tab = tab.min(4);
                true
            }
            UiAction::SandboxLoadLevel { index } => {
                let Some(id) = enzo_core::levels::LEVEL_IDS.get(index as usize).copied() else {
                    return true;
                };
                if self.world.sandbox_load_level(id).is_ok() {
                    self.tiles = TileRenderer::new(self.world.level(), self.assets.clone());
                    self.background =
                        Background::from_metadata(&self.world.level().metadata.background);
                    self.previous = self.world.snapshot();
                    self.current = self.previous.clone();
                    self.effects.clear();
                    self.camera.reset();
                    self.sandbox_tool.selected_level = index;
                }
                true
            }
            UiAction::SandboxSetBlockTool { block_mode, block } => {
                self.sandbox_tool.block_mode = if block_mode == 1 { 1 } else { 0 };
                if let Some(b) = block_id_from_code(block) {
                    if b != enzo_core::map::BlockId::Empty {
                        self.sandbox_tool.selected_block = b as u8;
                    }
                }
                self.sandbox_tool.tab = 1;
                true
            }
            UiAction::SandboxSetEnemy { kind } => {
                self.sandbox_tool.selected_enemy = kind;
                self.sandbox_tool.tab = 2;
                true
            }
            UiAction::SandboxSetItem { item } => {
                if enzo_core::entities::ItemKind::from_code(item).is_some() {
                    self.sandbox_tool.selected_item = item;
                }
                self.sandbox_tool.tab = 3;
                true
            }
            UiAction::SandboxApplyAt { x, y } => {
                // Normalized canvas coords (scaled by 1_000_000 in the bridge).
                let nx = (x as f32 / 1_000_000.0).clamp(0.0, 1.0);
                let ny = (y as f32 / 1_000_000.0).clamp(0.0, 1.0);
                self.apply_sandbox_tool_at_screen(nx, ny);
                true
            }
            _ => false,
        }
    }

    fn apply_sandbox_tool_at_screen(&mut self, screen_x: f32, screen_y: f32) {
        let world_pos = self.screen_to_world(screen_x, screen_y);
        match self.sandbox_tool.tab {
            1 => {
                let tx = (world_pos.x / enzo_core::map::TILE_SIZE).floor() as i32;
                let ty = (world_pos.y / enzo_core::map::TILE_SIZE).floor() as i32;
                if self.sandbox_tool.block_mode == 1 {
                    let _ = self.world.sandbox_remove_block(tx, ty);
                } else if let Some(block) = block_id_from_code(self.sandbox_tool.selected_block) {
                    let _ = self.world.sandbox_set_block(tx, ty, block);
                }
            }
            2 => {
                // Spawn selected enemy centered on the cursor world position.
                let (kind, size) = match self.sandbox_tool.selected_enemy {
                    1 => ("giant_slime", enzo_core::entities::GIANT_SLIME_SIZE),
                    2 => (
                        "betabot_jumper",
                        enzo_core::entities::actors::betabot::BETABOT_SIZE,
                    ),
                    3 => (
                        "betabot_puncher",
                        enzo_core::entities::actors::betabot::BETABOT_SIZE,
                    ),
                    4 => (
                        "betabot_flyer",
                        enzo_core::entities::actors::betabot::BETABOT_FLYER_SIZE,
                    ),
                    5 => (
                        "betabot_enzotella",
                        enzo_core::entities::actors::betabot::BETABOT_SIZE,
                    ),
                    6 => (
                        "betabot_mogger",
                        enzo_core::entities::actors::betabot::BETABOT_SIZE,
                    ),
                    7 => (
                        "betabot_screamer",
                        enzo_core::entities::actors::betabot::BETABOT_SIZE,
                    ),
                    _ => ("slime", enzo_core::entities::SLIME_SIZE),
                };
                let spawn_pos = enzo_core::math::Vec2::new(
                    world_pos.x - size.x * 0.5,
                    world_pos.y - size.y * 0.5,
                );
                let _ = self.world.sandbox_spawn_enemy(kind, spawn_pos);
            }
            3 => {
                if let Some(item) =
                    enzo_core::entities::ItemKind::from_code(self.sandbox_tool.selected_item)
                {
                    // Spawn item centered on the cursor world position.
                    let size = enzo_core::entities::ITEM_SIZE;
                    let spawn_pos = enzo_core::math::Vec2::new(
                        world_pos.x - size.x * 0.5,
                        world_pos.y - size.y * 0.5,
                    );
                    let _ = self.world.sandbox_spawn_item(item, spawn_pos);
                }
            }
            _ => {}
        }
    }

    /// Avança e desenha um frame. Retorna `true` quando o jogador pediu para
    /// voltar ao menu.
    fn frame(&mut self, frame_dt: f32, pointer: Pointer, sprites: &Sprites) -> Transition {
        self.time += frame_dt;
        self.camera.resize(vec2(screen_width(), screen_height()));
        if !self.paused {
            self.input.poll();
            if self.input.has_activity() || pointer.pressed {
                self.hint_timer = 0.0;
            }
        }
        let mut open_menu = if self.paused {
            false
        } else {
            self.input.take_menu_request()
        };

        if !self.paused {
            self.advance(frame_dt);
        }

        let alpha = (self.accumulator / DT).clamp(0.0, 1.0);
        self.effects.update(frame_dt);
        self.emit_continuous_particles();
        self.camera
            .update(frame_dt, &self.previous, &self.current, alpha);
        for id in crate::ui_bridge::drain_message_dismiss() {
            self.messages.dismiss_flash(id);
            if self.pickup_prompt_id == Some(id) {
                self.pickup_prompt_id = None;
                self.pickup_prompt_text = None;
            }
        }
        self.update_pickup_prompt();
        self.messages.update(frame_dt);
        self.publish_overlay(alpha);

        self.hint_timer = (self.hint_timer - frame_dt).max(0.0);
        self.tick_toast(frame_dt);

        render::draw_background(&self.background, &self.camera, self.time);
        render::draw_world(&mut render::RenderContext {
            sprites,
            tiles: &mut self.tiles,
            level: self.world.level(),
            previous: &self.previous,
            current: &self.current,
            alpha,
            camera: &self.camera,
            effects: &self.effects,
            time: self.time,
        });

        let toast = self
            .save_toast
            .as_ref()
            .map(|(text, remaining)| (text.as_str(), *remaining));
        let action = self.hud.draw(
            &self.current,
            &self.effects,
            self.i18n,
            pointer,
            self.time,
            self.hint_timer,
            toast,
        );

        if let Some(action) = action {
            match action {
                HudAction::Allocate(attribute) => self.pending_allocate = Some(attribute),
                HudAction::Restart => {
                    if self.world.phase() == enzo_core::world::GamePhase::Victory
                        && self.stage_id.is_some()
                    {
                        self.pending_return_overworld = true;
                    } else {
                        self.pending_restart = true;
                    }
                }
                HudAction::OpenMenu => open_menu = true,
            }
        }

        if self.pending_return_overworld {
            self.pending_return_overworld = false;
            // Exiting/retrying a match drops equipped items.
            self.world.clear_player_equipment(0);
            self.persist(Text::SaveReasonProgress);
            let save = self.world.store().player(0).and_then(SaveData::from_entity);
            return Transition::Start {
                slot: self.slot,
                save,
            };
        }

        if open_menu {
            self.persist(Text::SaveReasonProgress);
            return Transition::OpenMenu;
        }
        Transition::None
    }

    fn emit_continuous_particles(&mut self) {}

    /// Consome o tempo acumulado em ticks fixos. O primeiro tick do frame pode
    /// usar edges; os extras só repetem estados contínuos.
    fn advance(&mut self, frame_dt: f32) {
        self.camera
            .set_shake_intensity(crate::save::load_screen_shake_percent() as f32 / 100.0);
        self.accumulator += frame_dt;

        let ticks = tick_budget(self.accumulator);
        let mut first_tick = true;
        for _ in 0..ticks {
            let command = if first_tick {
                let mut command = self.input.take_command();
                if let Some(attribute) = self.pending_allocate.take() {
                    command.allocate = Some(attribute);
                }
                if self.pending_restart {
                    command.restart = true;
                    self.pending_restart = false;
                }
                command
            } else {
                self.last_command.without_edges()
            };
            self.last_command = command;
            first_tick = false;

            // Alterna os buffers: `previous` recebe o snapshot antigo e
            // `current` é reescrito no mesmo vetor, sem alocar por tick.
            std::mem::swap(&mut self.previous, &mut self.current);
            let output = self.world.step(TickInput::single(command));
            self.world.write_snapshot(&mut self.current);
            self.handle_events(&output.events);
            self.emit_water_effects();

            self.accumulator -= DT;
        }

        // Frame lento: descarta o backlog restante para não emendar uma fila
        // de ticks e transformar um atraso em travamento.
        if self.accumulator >= DT {
            self.accumulator = 0.0;
        }
    }

    fn trigger_screen_shake(&mut self, event: ScreenShakeEvent) {
        self.camera.add_shake(event.amount());
    }

    fn emit_water_effects(&mut self) {
        let level = self.world.level();
        for entity in &self.current.entities {
            let center =
                crate::convert::to_vec2(entity.pos) + crate::convert::to_vec2(entity.size) * 0.5;
            let rect = enzo_core::math::Rect::new(
                entity.pos.x,
                entity.pos.y,
                entity.size.x,
                entity.size.y,
            );
            let in_water = level.rect_overlaps_fluid(rect);
            let prev = self.previous.entities.iter().find(|e| e.id == entity.id);
            let was_in_water = prev
                .map(|p| {
                    level.rect_overlaps_fluid(enzo_core::math::Rect::new(
                        p.pos.x, p.pos.y, p.size.x, p.size.y,
                    ))
                })
                .unwrap_or(false);

            // Splash when entering water from above.
            if in_water && !was_in_water {
                let vel_y = prev.map(|p| p.vel.y).unwrap_or(entity.vel.y);
                if vel_y > 20.0 || entity.vel.y > 20.0 {
                    let surface_y =
                        (center.y / enzo_core::map::TILE_SIZE).floor() * enzo_core::map::TILE_SIZE;
                    let pos = macroquad::prelude::vec2(center.x, surface_y + 2.0);
                    self.effects.splash(pos);
                }
            }

            // Bubbles when moving across water.
            if in_water {
                let speed = (entity.vel.x * entity.vel.x + entity.vel.y * entity.vel.y).sqrt();
                if speed > 18.0 && (self.current.tick + entity.id.0 as u64).is_multiple_of(10) {
                    let pos = macroquad::prelude::vec2(
                        center.x - entity.facing as f32 * 6.0,
                        center.y + entity.size.y * 0.1,
                    );
                    self.effects.bubbles(pos);
                }
            }
        }
    }

    fn handle_events(&mut self, events: &[GameEvent]) {
        use crate::messages::FloatingKind;
        use enzo_core::events::SkillRejectReason;
        use enzo_core::skills::SkillId;
        for event in events {
            match event {
                GameEvent::ItemPicked {
                    player,
                    item,
                    unlocked_skills,
                }
                | GameEvent::ItemEquipped {
                    player,
                    item,
                    unlocked_skills,
                    ..
                } => {
                    let sfx = match item {
                        enzo_core::entities::item::ItemKind::EnzotellaBig
                        | enzo_core::entities::item::ItemKind::EnzotellaMedium
                        | enzo_core::entities::item::ItemKind::EnzotellaSmall => "heal",
                        enzo_core::entities::item::ItemKind::WineCup => "aura_refill",
                        _ => "pickup",
                    };
                    ui_bridge::push_audio_sfx(sfx);
                    let name = self.i18n.item(*item);
                    let unlocked_names: Vec<String> = unlocked_skills
                        .iter()
                        .map(|s| self.i18n.skill(*s).to_owned())
                        .collect();
                    let text = self.i18n.picked_up_item(name, &unlocked_names);
                    self.messages.spawn_flash(
                        self.i18n.t(crate::i18n::Text::ItemFlashTitle),
                        text,
                        Vec::new(),
                        true,
                        3.5,
                    );
                    if let Some(pos) = entity_center(&self.current, *player) {
                        self.messages.spawn_floating(
                            name.to_owned(),
                            FloatingKind::Event,
                            Some(*player),
                            pos,
                            1.0,
                        );
                    }
                }
                GameEvent::ItemDropped { .. } => {}
                other => match *other {
                    GameEvent::SkillHit {
                        target,
                        damage,
                        skill,
                        combo: _combo,
                        ..
                    } => {
                        ui_bridge::push_audio_sfx("hit");
                        if let Some(pos) = entity_center(&self.current, target) {
                            let color = match skill {
                                SkillId::Melee => AURA,
                                SkillId::Mogging | SkillId::EnzotellaShot => PURPLE,
                                _ => STEEL,
                            };
                            self.effects.sparks(pos, color, 6);
                            self.messages.spawn_floating(
                                format!("-{damage:.0}"),
                                FloatingKind::Damage,
                                Some(target),
                                pos,
                                0.9,
                            );
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::SkillHit {
                            heavy: matches!(skill, SkillId::Mogging),
                        });
                    }
                    GameEvent::SkillProjectileSpawned { owner, skill, .. } => {
                        if let Some(pos) = entity_center(&self.current, owner) {
                            self.effects.sparks(pos, PURPLE, 10);
                            if !matches!(
                                skill,
                                SkillId::EnzotellaShot | SkillId::Mogging | SkillId::Shout
                            ) {
                                let label = self.i18n.skill(skill);
                                self.messages.spawn_floating(
                                    label.to_owned(),
                                    FloatingKind::Event,
                                    Some(owner),
                                    pos,
                                    0.9,
                                );
                            }
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::ProjectileSpawned);
                    }
                    GameEvent::SkillProjectileBlocked { owner, .. } => {
                        if let Some(pos) = entity_center(&self.current, owner) {
                            self.effects.sparks(pos, STEEL, 5);
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::ProjectileBlocked);
                    }
                    GameEvent::SkillRejected { player, reason, .. } => {
                        if let Some(pos) = entity_center(&self.current, player) {
                            match reason {
                                SkillRejectReason::NoAura => {
                                    self.effects.aura_flash = 0.45;
                                    self.messages.spawn_floating(
                                        self.i18n.t(Text::EffectNoAura).to_owned(),
                                        FloatingKind::Warning,
                                        Some(player),
                                        pos,
                                        0.9,
                                    );
                                }
                                SkillRejectReason::Cooldown => {}
                                SkillRejectReason::Unavailable(_) => {
                                    self.messages.spawn_floating(
                                        self.i18n.t(Text::SkillLocked).to_owned(),
                                        FloatingKind::Warning,
                                        Some(player),
                                        pos,
                                        0.9,
                                    );
                                }
                                SkillRejectReason::EmptySlot => {}
                            }
                        }
                    }
                    GameEvent::SkillActivated { skill, .. } => {
                        if let Some(sfx) = skill.def().assets.cast_sfx {
                            ui_bridge::push_audio_sfx(sfx);
                        }
                        if let Some(shake) = ScreenShakeEvent::for_successful_activation(skill) {
                            self.trigger_screen_shake(shake);
                        }
                    }
                    GameEvent::LoadoutChanged { .. }
                    | GameEvent::BlockDamaged { .. }
                    | GameEvent::BlockDestroyed { .. } => {}
                    GameEvent::PlayerDamaged { player, damage, .. } => {
                        ui_bridge::push_audio_sfx("hurt");
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.effects.hurt(pos);
                            self.messages.spawn_floating(
                                format!("-{damage:.0}"),
                                FloatingKind::Damage,
                                Some(player),
                                pos,
                                0.9,
                            );
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::PlayerDamaged);
                    }
                    GameEvent::EnemyKilled { enemy, xp } => {
                        ui_bridge::push_audio_sfx("death");
                        if let Some(pos) = entity_center(&self.current, enemy) {
                            self.effects.sparks(pos, GOLD, 14);
                        }
                        let player_pos =
                            self.current.player().map(|p| to_vec2(p.pos + p.size * 0.5));
                        let player_id = self.current.player().map(|p| p.id);
                        if let Some(pos) = player_pos {
                            self.messages.spawn_floating(
                                format!("+{xp:.0} XP"),
                                FloatingKind::Xp,
                                player_id,
                                pos,
                                1.1,
                            );
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::EnemyKilled);
                    }
                    GameEvent::LevelUp { player, level } => {
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.messages.spawn_floating(
                                format!("{} {level}!", self.i18n.t(Text::EffectLevel)),
                                FloatingKind::LevelUp,
                                Some(player),
                                pos,
                                1.4,
                            );
                            self.effects.sparks(pos, GOLD, 18);
                        }
                        self.messages.spawn_flash(
                            self.i18n.t(Text::LevelUpTitle),
                            self.i18n.t(Text::PointsToSpend),
                            vec![crate::messages::FlashAction {
                                id: "open_status".to_owned(),
                                label: self.i18n.t(Text::Status).to_owned(),
                                action: "open_status".to_owned(),
                            }],
                            true,
                            0.0,
                        );
                        self.effects.aura_flash = 0.7;
                        self.trigger_screen_shake(ScreenShakeEvent::LevelChanged);
                    }
                    GameEvent::LevelDown { player, level } => {
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.messages.spawn_floating(
                                format!("-{} {level}", self.i18n.t(Text::EffectLevel)),
                                FloatingKind::Warning,
                                Some(player),
                                pos,
                                1.2,
                            );
                            self.effects.sparks(pos, RED, 10);
                        }
                        self.trigger_screen_shake(ScreenShakeEvent::LevelChanged);
                        self.persist(Text::SaveReasonProgress);
                    }
                    GameEvent::PlayerDied { player } => {
                        ui_bridge::push_audio_sfx("death");
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.effects.sparks(pos, RED, 16);
                        }
                        self.effects.hurt_flash = 0.7;
                        self.trigger_screen_shake(ScreenShakeEvent::PlayerDied);
                        self.persist(Text::SaveReasonDeath);
                    }
                    GameEvent::Victory { player } => {
                        ui_bridge::push_audio_sfx("flag");
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.effects.sparks(pos, GOLD, 24);
                        }
                        self.effects.victory_flash = 1.2;
                        self.trigger_screen_shake(ScreenShakeEvent::Victory);
                        if let (Some(stage_id), Some(ow)) =
                            (&self.stage_id, &mut self.overworld_save)
                        {
                            ow.mark_cleared(stage_id);
                            ow.last_stage = Some(stage_id.clone());
                            crate::save::store_overworld_slot(self.slot, ow);
                        }
                    }
                    GameEvent::AttributeAllocated { player, attribute } => {
                        if let Some(pos) = entity_center(&self.current, player) {
                            self.messages.spawn_floating(
                                format!("+{}", self.i18n.attribute(attribute)),
                                FloatingKind::Event,
                                Some(player),
                                pos,
                                0.9,
                            );
                        }
                        self.persist(Text::SaveReasonAttribute);
                    }
                    GameEvent::PhaseRestarted { .. } => {
                        self.camera.reset();
                        self.effects.clear();
                        self.messages.clear();
                    }
                    GameEvent::SaveRequested => self.persist(Text::SaveReasonProgress),
                    GameEvent::ItemPicked { .. }
                    | GameEvent::ItemEquipped { .. }
                    | GameEvent::ItemDropped { .. } => {}
                },
            }
        }
    }

    fn persist(&mut self, reason: Text) {
        if self.is_sandbox {
            // Sandbox/debug sessions are isolated and must not write campaign saves.
            return;
        }
        let Some(data) = self.world.save_data() else {
            return;
        };
        let show_toast = !matches!(reason, Text::SaveReasonProgress);
        let reason = self.i18n.t(reason).to_owned();
        match save::store_slot(self.slot, &data) {
            Ok(()) => {
                if show_toast {
                    self.save_toast = Some((reason, SAVE_TOAST_TIME));
                }
            }
            Err(err) => {
                warn!("save: {err}");
                self.save_toast = Some((
                    format!("{}: {err}", self.i18n.t(Text::SaveFailed)),
                    SAVE_TOAST_TIME,
                ));
            }
        }
    }

    fn interactable_pickup_prompt(&self) -> Option<String> {
        let player = self.world.store().player(0)?;
        if !player.health.is_alive() {
            return None;
        }
        let p = player.rect();
        let mut best: Option<(i64, enzo_core::entities::item::ItemKind)> = None;
        for e in self.world.store().iter() {
            let Some(item) = e.item().copied() else {
                continue;
            };
            if !matches!(
                item.pickup().mode,
                enzo_core::entities::item::ItemPickupMode::Interact
            ) {
                continue;
            }
            let rect = e.rect();
            if !p.overlaps(rect) {
                continue;
            }
            let dx = (rect.center().x - p.center().x) as i64;
            let dy = (rect.center().y - p.center().y) as i64;
            let d2 = dx * dx + dy * dy;
            if best.map(|(bd, _)| d2 < bd).unwrap_or(true) {
                best = Some((d2, item.kind));
            }
        }
        let (_, kind) = best?;
        let name = self.i18n.item(kind);
        let key = self
            .input
            .bindings
            .primary_key_label(enzo_core::input::InputAction::Interact);
        Some(self.i18n.pickup_prompt(&key, name))
    }

    fn nearby_sign_prompt(&self) -> Option<String> {
        let player = self.world.store().player(0)?;
        if !player.health.is_alive() {
            return None;
        }
        let p = player.rect();
        let lang = self.i18n.language().code();
        for sign in &self.world.level().sign_texts {
            let tx = sign.tile.0 as f32 * enzo_core::map::TILE_SIZE;
            let ty = sign.tile.1 as f32 * enzo_core::map::TILE_SIZE;
            let rect = enzo_core::math::Rect::new(
                tx,
                ty,
                enzo_core::map::TILE_SIZE,
                enzo_core::map::TILE_SIZE,
            );
            let area = enzo_core::math::Rect::new(
                rect.x - 10.0,
                rect.y - 10.0,
                rect.w + 20.0,
                rect.h + 20.0,
            );
            if p.overlaps(area) {
                if let Some(text) = sign.text_for_lang(lang) {
                    return Some(text.to_owned());
                }
            }
        }
        None
    }

    fn update_pickup_prompt(&mut self) {
        let short_width = screen_width() < 900.0;
        let (title, prompt) = if self.paused {
            (self.i18n.t(crate::i18n::Text::PickupFlashTitle), None)
        } else if let Some(text) = self.interactable_pickup_prompt() {
            if short_width {
                (self.i18n.t(crate::i18n::Text::PickupFlashTitle), None)
            } else {
                (self.i18n.t(crate::i18n::Text::PickupFlashTitle), Some(text))
            }
        } else if let Some(text) = self.nearby_sign_prompt() {
            ("", Some(text))
        } else {
            (self.i18n.t(crate::i18n::Text::PickupFlashTitle), None)
        };
        match prompt {
            Some(text) if self.pickup_prompt_text.as_deref() == Some(text.as_str()) => {}
            Some(text) => {
                if let Some(id) = self.pickup_prompt_id.take() {
                    self.messages.dismiss_flash(id);
                }
                let id = self
                    .messages
                    .spawn_flash(title, text.clone(), Vec::new(), false, 0.0);
                self.pickup_prompt_id = Some(id);
                self.pickup_prompt_text = Some(text);
            }
            None => {
                if let Some(id) = self.pickup_prompt_id.take() {
                    self.messages.dismiss_flash(id);
                }
                self.pickup_prompt_text = None;
            }
        }
    }

    fn publish_overlay(&self, alpha: f32) {
        let overlay = self
            .messages
            .snapshot(&self.camera, &self.previous, &self.current, alpha);
        if let Ok(json) = serde_json::to_string(&overlay) {
            crate::ui_bridge::set_overlay_state_json(json);
        }
    }

    fn tick_toast(&mut self, frame_dt: f32) {
        let expired = match self.save_toast.as_mut() {
            Some((_, remaining)) => {
                *remaining -= frame_dt;
                *remaining <= 0.0
            }
            None => false,
        };
        if expired {
            self.save_toast = None;
        }
    }

    fn game_toast_text(&self) -> Option<&str> {
        self.save_toast.as_ref().map(|(text, _)| text.as_str())
    }

    fn pickup_available(&self) -> bool {
        self.interactable_pickup_prompt().is_some()
    }
}

fn ensure_preview_target(target: &mut Option<RenderTarget>, w: u32, h: u32) -> RenderTarget {
    if let Some(rt) = target {
        if rt.texture.width() as u32 == w && rt.texture.height() as u32 == h {
            return rt.clone();
        }
    }
    let rt = render_target(w, h);
    rt.texture.set_filter(FilterMode::Nearest);
    *target = Some(rt.clone());
    rt
}

fn update_character_preview_bridge(
    target: &mut Option<RenderTarget>,
    sprites: &Sprites,
    character: enzo_core::entities::PlayableCharacter,
    profile: enzo_core::entities::VisualProfile,
    time: f32,
) {
    const W: u32 = 96;
    const H: u32 = 128;
    let rt = ensure_preview_target(target, W, H);
    let w = W as f32;
    let h = H as f32;

    let mut cam = Camera2D::from_display_rect(Rect::new(0.0, 0.0, w, h));
    cam.render_target = Some(rt.clone());
    set_camera(&cam);
    clear_background(Color::new(0.0, 0.0, 0.0, 0.0));

    let ground_y = h * 0.80;
    // Sky gradient.
    let bands = 24;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let top = Color::from_rgba(90, 170, 255, 255);
        let bottom = Color::from_rgba(185, 225, 255, 255);
        let c = Color::new(
            top.r + (bottom.r - top.r) * t,
            top.g + (bottom.g - top.g) * t,
            top.b + (bottom.b - top.b) * t,
            1.0,
        );
        let y0 = ground_y * (i as f32 / bands as f32);
        let y1 = ground_y * ((i + 1) as f32 / bands as f32);
        draw_rectangle(0.0, y0, w, (y1 - y0) + 1.0, c);
    }
    // Ground.
    draw_rectangle(
        0.0,
        ground_y,
        w,
        h - ground_y,
        Color::from_rgba(92, 170, 80, 255),
    );
    draw_line(
        10.0,
        ground_y,
        w - 10.0,
        ground_y,
        1.0,
        Color::from_rgba(70, 120, 60, 200),
    );
    let foot = vec2(w * 0.5, ground_y);
    match character {
        enzo_core::entities::PlayableCharacter::Valentina => {
            let _ = sprites.draw_valentina_rig(
                "idle", time, foot, false, WHITE, profile, false, 0.0, 0, 0.0,
            );
        }
        _ => {
            let _ = sprites.draw_enzo_rig(
                "idle", time, foot, false, WHITE, profile, false, 0.0, 0, 0.0,
            );
        }
    }

    set_default_camera();

    let data = rt.texture.get_texture_data();
    let row_len = (data.width as usize) * 4;
    let mut rgba = vec![0u8; data.bytes.len()];
    for y in 0..(data.height as usize) {
        let src_y = data.height as usize - 1 - y;
        let src = src_y * row_len;
        let dst = y * row_len;
        if src + row_len <= data.bytes.len() && dst + row_len <= rgba.len() {
            rgba[dst..dst + row_len].copy_from_slice(&data.bytes[src..src + row_len]);
        }
    }
    ui_bridge::set_character_preview(data.width as u16, data.height as u16, rgba);
}

fn draw_pause_overlay() {
    set_default_camera();
    draw_rectangle(
        0.0,
        0.0,
        screen_width(),
        screen_height(),
        Color::from_rgba(8, 10, 22, 140),
    );
}

fn draw_menu_canvas_background(time: f32) {
    // Stable background to avoid black flashing while DOM menu/assets are active.
    set_default_camera();
    let w = screen_width();
    let h = screen_height();
    let top = Color::from_rgba(18, 24, 52, 255);
    let bottom = Color::from_rgba(74, 122, 156, 255);
    let bands = 24;
    for i in 0..bands {
        let t = i as f32 / (bands - 1) as f32;
        let c = Color::new(
            top.r + (bottom.r - top.r) * t,
            top.g + (bottom.g - top.g) * t,
            top.b + (bottom.b - top.b) * t,
            1.0,
        );
        let bh = h / bands as f32;
        draw_rectangle(0.0, i as f32 * bh, w, bh + 1.0, c);
    }
    let pulse = (time * 0.8).sin() * 0.5 + 0.5;
    draw_circle(
        w * 0.82,
        h * 0.18,
        h * 0.05 + pulse * 2.0,
        Color::from_rgba(255, 240, 190, 70),
    );
}

fn block_id_from_code(code: u8) -> Option<enzo_core::map::BlockId> {
    use enzo_core::map::BlockId;
    Some(match code {
        x if x == BlockId::Empty as u8 => BlockId::Empty,
        x if x == BlockId::Ground as u8 => BlockId::Ground,
        x if x == BlockId::Block as u8 => BlockId::Block,
        x if x == BlockId::Platform as u8 => BlockId::Platform,
        x if x == BlockId::Crate as u8 => BlockId::Crate,
        x if x == BlockId::FlagBottom as u8 => BlockId::FlagBottom,
        x if x == BlockId::FlagTop as u8 => BlockId::FlagTop,
        x if x == BlockId::BreakableStone as u8 => BlockId::BreakableStone,
        x if x == BlockId::InvisibleBlock as u8 => BlockId::InvisibleBlock,
        x if x == BlockId::Water as u8 => BlockId::Water,
        x if x == BlockId::Ladder as u8 => BlockId::Ladder,
        _ => return None,
    })
}

/// Quantos ticks de simulação cabem no tempo acumulado, respeitando o teto por
/// frame. Fora do laço para poder testar sem navegador.
fn tick_budget(accumulator: f32) -> u32 {
    if accumulator < DT {
        return 0;
    }
    (accumulator / DT).floor().min(MAX_TICKS_PER_FRAME as f32) as u32
}

/// Centro visual de uma entidade no snapshot atual.
fn entity_center(snapshot: &WorldSnapshot, id: EntityId) -> Option<Vec2> {
    snapshot
        .entities
        .iter()
        .find(|entity| entity.id == id)
        .map(|entity| to_vec2(entity.pos + entity.size * 0.5))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tick_budget_waits_for_a_full_step() {
        assert_eq!(tick_budget(0.0), 0);
        assert_eq!(tick_budget(DT * 0.99), 0);
        assert_eq!(tick_budget(DT), 1);
    }

    #[test]
    fn tick_budget_caps_catch_up_ticks() {
        assert_eq!(tick_budget(DT * 3.0), 3);
        assert_eq!(tick_budget(DT * 12.0), MAX_TICKS_PER_FRAME);
        assert_eq!(tick_budget(MAX_FRAME_TIME), MAX_TICKS_PER_FRAME);
    }
}
