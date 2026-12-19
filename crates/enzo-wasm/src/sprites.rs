//! Lazy-loaded modular sprites/assets.
//!
//! Assets/textures are requested on demand and loaded via non-blocking polling
//! from the main loop, so rendering continues with placeholders while downloads
//! complete (no black flashes from blocked frames).
//!
//! Legacy `assets/sprites/*` monolithic sheets are not used.

use std::cell::RefCell;
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

use enzo_core::entities::{ItemKind, VisualProfile};
use macroquad::prelude::*;

use crate::assets::{draw_lazy, pump_assets, AssetStore};
use crate::rig::{HumanoidRig, ResolvedFrame};

pub const TILE_CELL: f32 = 16.0;
pub const HUMANOID_ACTOR_CELL: f32 = 64.0;
pub const ACTOR_CELL: f32 = 32.0;
pub const ITEM_WORLD_SIZE: f32 = 16.0;

pub const TILES_SHEET_PATH: &str = "assets/blocks/tiles.png";
pub const SLIME_SHEET_PATH: &str = "assets/entities/slime/sheet.png";

pub mod skill_fx {
    pub const MOGGING_PROJECTILE: &str = "assets/skills/mogging/projectile.png";
    pub const MELEE_IMPACT: &str = "assets/skills/melee/impact.png";
    pub const ENZOTELLA_PROJECTILE: &str = "assets/skills/enzotella_shot/projectile.png";
    pub const SHOUT_WAVE: &str = "assets/skills/shout/wave.png";
    pub const JUMP_DUST: &str = "assets/skills/jump/dust.png";
    pub const DASH_TRAIL: &str = "assets/skills/dash/trail.png";
}

pub mod slime {
    pub const WALK_A: usize = 0;
    pub const WALK_B: usize = 1;
    pub const STRETCH: usize = 2;
    pub const HURT: usize = 3;
    pub const DYING_A: usize = 4;
    pub const DYING_B: usize = 5;
}

pub mod betabot {
    pub const IDLE_A: usize = 0;
    pub const IDLE_B: usize = 1;
    pub const WALK_A: usize = 2;
    pub const WALK_B: usize = 3;
    pub const HURT: usize = 4;
    pub const DYING_A: usize = 5;
    pub const DYING_B: usize = 6;
    pub const ATTACK_A: usize = 7;
}

pub fn betabot_sheet_path(species: enzo_core::entities::EnemySpecies) -> &'static str {
    use enzo_core::entities::EnemySpecies;
    match species {
        EnemySpecies::BetabotJumper => "assets/entities/betabot_jumper/sheet.png",
        EnemySpecies::BetabotPuncher => "assets/entities/betabot_puncher/sheet.png",
        EnemySpecies::BetabotFlyer => "assets/entities/betabot_flyer/sheet.png",
        EnemySpecies::BetabotEnzotella => "assets/entities/betabot_enzotella/sheet.png",
        EnemySpecies::BetabotMogger => "assets/entities/betabot_mogger/sheet.png",
        EnemySpecies::BetabotScreamer => "assets/entities/betabot_screamer/sheet.png",
        _ => SLIME_SHEET_PATH,
    }
}

pub mod tile {
    pub const GROUND_TOP: usize = 0;
    pub const GROUND_FILL: usize = 1;
    pub const BLOCK: usize = 2;
    pub const PLATFORM: usize = 3;
    pub const CRATE: usize = 4;
    pub const CRATE_DAMAGED_1: usize = 5;
    pub const CRATE_DAMAGED_2: usize = 6;
    pub const FLAG_BOTTOM: usize = 7;
    pub const FLAG_TOP: usize = 8;
    pub const BREAKABLE_STONE: usize = 9;
    pub const BREAKABLE_STONE_DAMAGED_1: usize = 10;
    pub const BREAKABLE_STONE_DAMAGED_2: usize = 11;
    pub const WATER_TOP_0: usize = 12;
    pub const WATER_TOP_1: usize = 13;
    pub const WATER_TOP_2: usize = 14;
    pub const WATER_TOP_3: usize = 15;
    pub const WATER_FILL_0: usize = 16;
    pub const WATER_FILL_1: usize = 17;
    pub const WATER_FILL_2: usize = 18;
    pub const WATER_FILL_3: usize = 19;
    pub const LADDER: usize = 20;
}

type BoxFut<T> = Pin<Box<dyn Future<Output = T>>>;

fn noop_waker() -> Waker {
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    fn wake(_: *const ()) {}
    fn wake_by_ref(_: *const ()) {}
    fn drop(_: *const ()) {}
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, wake, wake_by_ref, drop);
    unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) }
}

fn poll_once<T>(fut: &mut BoxFut<T>) -> Poll<T> {
    let waker = noop_waker();
    let mut cx = Context::from_waker(&waker);
    fut.as_mut().poll(&mut cx)
}

enum RigState {
    Empty,
    Loading(BoxFut<HumanoidRig>),
    Ready(Box<HumanoidRig>),
}

struct LazyRig {
    id: &'static str,
    state: RigState,
}

impl LazyRig {
    fn new(id: &'static str) -> Self {
        Self {
            id,
            state: RigState::Empty,
        }
    }
}

pub struct Sprites {
    pub assets: AssetStore,
    enzo_rig: RefCell<LazyRig>,
    valentina_rig: RefCell<LazyRig>,
}

impl Sprites {
    pub fn new() -> Self {
        let assets = AssetStore::new();
        assets.request(TILES_SHEET_PATH.to_owned());
        Self {
            assets,
            enzo_rig: RefCell::new(LazyRig::new("enzo")),
            valentina_rig: RefCell::new(LazyRig::new("valentina")),
        }
    }

    /// Progress lazy asset/rig loading without blocking. Renders use placeholders meanwhile.
    pub fn pump(&self) {
        pump_assets(&self.assets, 2);
        self.pump_rig(&self.enzo_rig);
        self.pump_rig(&self.valentina_rig);
    }

    fn pump_rig(&self, slot: &RefCell<LazyRig>) {
        let mut r = slot.borrow_mut();
        let (id, should_start) = match &r.state {
            RigState::Empty => (r.id, true),
            RigState::Loading(_) => (r.id, false),
            RigState::Ready(_) => return,
        };
        if should_start {
            let fut = Box::pin(HumanoidRig::load(id));
            r.state = RigState::Loading(fut);
            return;
        }
        if let RigState::Loading(fut) = &mut r.state {
            if let Poll::Ready(rig) = poll_once(fut) {
                r.state = RigState::Ready(Box::new(rig));
            }
        }
    }

    fn ensure_rig(&self, slot: &RefCell<LazyRig>) {
        self.pump_rig(slot);
    }

    pub fn tiles_texture(&self) -> Option<Texture2D> {
        self.assets.get_or_request(TILES_SHEET_PATH)
    }

    fn profile_hair_texture(&self, character: &str, profile: VisualProfile) -> Option<Texture2D> {
        let path = format!(
            "assets/entities/{character}/layers/hair_style_{}.png",
            profile.hair_style % 8
        );
        self.assets.get_or_request(&path)
    }

    fn profile_face_texture(
        &self,
        character: &str,
        profile: VisualProfile,
        expression: &str,
    ) -> Option<Texture2D> {
        let style = profile.face % 8;
        let path = match expression {
            "blink" => format!("assets/entities/{character}/layers/face_{style}_blink.png"),
            "pain" => format!("assets/entities/{character}/layers/face_{style}_pain.png"),
            "cry" => format!("assets/entities/{character}/layers/face_{style}_cry.png"),
            _ => format!("assets/entities/{character}/layers/face_{style}.png"),
        };
        self.assets.get_or_request(&path).or_else(|| {
            self.assets.get_or_request(&format!(
                "assets/entities/{character}/layers/face_{style}.png"
            ))
        })
    }

    fn face_expression(dead: bool, iframes: f32, time: f32, seed: u32) -> &'static str {
        if dead {
            return "cry";
        }
        if iframes > 0.0 {
            // Cry sometimes on hit, otherwise pain.
            let bucket = ((time * 13.0) as u32).wrapping_add(seed.wrapping_mul(2654435761));
            return if bucket.is_multiple_of(3) {
                "cry"
            } else {
                "pain"
            };
        }
        // Occasional blink (short and infrequent).
        let t = time + seed as f32 * 0.37;
        let cycle = (t * 0.28).fract();
        if cycle > 0.988 {
            "blink"
        } else {
            "normal"
        }
    }

    /// Resolves a humanoid frame and draws it anchored to entity feet (bottom-center).
    /// Returns the resolved frame (for aligned overlays) if drawn from a ready rig.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_enzo_rig(
        &self,
        clip: &str,
        time: f32,
        foot: Vec2,
        flip_x: bool,
        tint: Color,
        profile: VisualProfile,
        dead: bool,
        iframes: f32,
        seed: u32,
        rotation: f32,
    ) -> Option<ResolvedFrame> {
        self.ensure_rig(&self.enzo_rig);
        let hair = self.profile_hair_texture("enzo", profile);
        let expression = Self::face_expression(dead, iframes, time, seed);
        let face = self.profile_face_texture("enzo", profile, expression);
        let r = self.enzo_rig.borrow();
        if let RigState::Ready(rig) = &r.state {
            if let Some(frame) = rig.resolve_frame(clip, time) {
                let dest = frame.dest_for_foot(foot.x, foot.y);
                rig.draw_rotated(
                    clip,
                    time,
                    dest,
                    flip_x,
                    tint,
                    profile,
                    hair.as_ref(),
                    face.as_ref(),
                    rotation,
                );
                return Some(frame);
            }
        }
        // Placeholder/fallback (legacy 64x64 anchored at feet).
        let dest = Rect::new(foot.x - 32.0, foot.y - 62.0, 64.0, 64.0);
        HumanoidRig::draw_placeholder(clip, time, dest, flip_x, tint);
        None
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_valentina_rig(
        &self,
        clip: &str,
        time: f32,
        foot: Vec2,
        flip_x: bool,
        tint: Color,
        profile: VisualProfile,
        dead: bool,
        iframes: f32,
        seed: u32,
        rotation: f32,
    ) -> Option<ResolvedFrame> {
        self.ensure_rig(&self.valentina_rig);
        let hair = self.profile_hair_texture("valentina", profile);
        let expression = Self::face_expression(dead, iframes, time, seed);
        let face = self.profile_face_texture("valentina", profile, expression);
        let r = self.valentina_rig.borrow();
        if let RigState::Ready(rig) = &r.state {
            if let Some(frame) = rig.resolve_frame(clip, time) {
                let dest = frame.dest_for_foot(foot.x, foot.y);
                rig.draw_rotated(
                    clip,
                    time,
                    dest,
                    flip_x,
                    tint,
                    profile,
                    hair.as_ref(),
                    face.as_ref(),
                    rotation,
                );
                return Some(frame);
            }
        }
        let dest = Rect::new(foot.x - 32.0, foot.y - 62.0, 64.0, 64.0);
        HumanoidRig::draw_placeholder(clip, time, dest, flip_x, tint);
        None
    }

    /// Resolves current humanoid frame (source/layout) without drawing.
    pub fn rig_frame(&self, character: &str, clip: &str, time: f32) -> Option<ResolvedFrame> {
        let slot = if character == "valentina" {
            &self.valentina_rig
        } else {
            &self.enzo_rig
        };
        self.ensure_rig(slot);
        let r = slot.borrow();
        if let RigState::Ready(rig) = &r.state {
            return rig.resolve_frame(clip, time);
        }
        None
    }

    /// Compatibility: source rect only.
    pub fn rig_frame_source(&self, character: &str, clip: &str, time: f32) -> Option<Rect> {
        self.rig_frame(character, clip, time).map(|f| f.source)
    }

    pub fn draw_slime(&self, frame: usize, dest: Rect, flip_x: bool, tint: Color) {
        let source = Rect::new(frame as f32 * ACTOR_CELL, 0.0, ACTOR_CELL, ACTOR_CELL);
        draw_lazy(
            &self.assets,
            SLIME_SHEET_PATH,
            Some(source),
            dest,
            flip_x,
            tint,
        );
    }

    pub fn draw_betabot(
        &self,
        species: enzo_core::entities::EnemySpecies,
        frame: usize,
        dest: Rect,
        flip_x: bool,
        tint: Color,
    ) {
        let source = Rect::new(frame as f32 * ACTOR_CELL, 0.0, ACTOR_CELL, ACTOR_CELL);
        draw_lazy(
            &self.assets,
            betabot_sheet_path(species),
            Some(source),
            dest,
            flip_x,
            tint,
        );
    }

    pub fn draw_flag(&self, _dest: Rect, _tint: Color) {
        let _ = self;
    }

    pub fn draw_item_world(&self, kind: ItemKind, dest: Rect, tint: Color) {
        let path = kind.world_sprite_path();
        if !draw_lazy(&self.assets, path, None, dest, false, tint) {
            draw_rectangle(
                dest.x + 2.0,
                dest.y + 2.0,
                dest.w - 4.0,
                dest.h - 4.0,
                Color::from_rgba(246, 196, 69, 140),
            );
        }
    }

    pub fn draw_item_equipped_rig(
        &self,
        kind: ItemKind,
        source: Option<Rect>,
        dest: Rect,
        flip_x: bool,
        tint: Color,
        profile: VisualProfile,
    ) {
        self.draw_item_equipped_rig_rot(kind, source, dest, flip_x, tint, profile, 0.0);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn draw_item_equipped_rig_rot(
        &self,
        kind: ItemKind,
        source: Option<Rect>,
        dest: Rect,
        flip_x: bool,
        tint: Color,
        profile: VisualProfile,
        rotation: f32,
    ) {
        let Some(src) = source else {
            return;
        };
        let overlay = format!("assets/items/{}/layers/humanoid_overlay.png", kind.id());
        if let Some(tex) = self.assets.get_optional(&overlay) {
            let tw = tex.width();
            let th = tex.height();
            let can_draw = if src.w == 32.0 && src.h == 32.0 {
                // Legacy strip overlay (32px cells).
                tw >= src.x + src.w && th >= src.y + src.h
            } else {
                // Full rig-layout overlay: same source rect space as entity sheet.
                tw >= src.x + src.w && th >= src.y + src.h && (tw > 64.0 || th > 64.0)
            };
            if can_draw {
                // Detail/secondary color is applied to selected accessories.
                let draw_tint = match kind {
                    ItemKind::Sneakers67 => {
                        crate::rig::detail_tint(profile.outfit_top_detail1, tint)
                    }
                    ItemKind::FlyingCape => crate::rig::detail_tint(profile.shoes, tint),
                    ItemKind::Headphone => {
                        crate::rig::detail_tint(profile.outfit_top_detail1, tint)
                    }
                    ItemKind::SmartWatch | ItemKind::EnzotellaGun | ItemKind::MoggerGun => {
                        crate::rig::detail_tint(profile.shoes, tint)
                    }
                    _ => tint,
                };
                crate::rig::draw_sheet_tex_rot(&tex, src, dest, flip_x, draw_tint, rotation);
                return;
            }
        }
        if kind.data().slot().is_some() {
            let _ = self.assets.get_or_request(&overlay);
        }
    }

    pub fn draw_skill_fx(&self, path: &str, dest: Rect, flip_x: bool, tint: Color) {
        if !draw_lazy(&self.assets, path, None, dest, flip_x, tint) {
            draw_circle(
                dest.x + dest.w * 0.5,
                dest.y + dest.h * 0.5,
                dest.w * 0.22,
                Color::new(tint.r, tint.g, tint.b, tint.a * 0.45),
            );
        }
    }
}

impl Default for Sprites {
    fn default() -> Self {
        Self::new()
    }
}

// (embedded strip fallback removed: matrix rigs resolve from manifest; loading shows placeholder)
