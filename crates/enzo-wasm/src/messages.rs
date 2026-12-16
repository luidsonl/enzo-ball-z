//! Transient UI/game messages (presentation only).
//!
//! This module owns message state for DOM overlays. It does not change game rules.

use macroquad::prelude::{screen_height, screen_width, Vec2};
use serde::Serialize;

use enzo_core::entities::EntityId;
use enzo_core::snapshot::WorldSnapshot;

use crate::camera::GameCamera;
use crate::render;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FloatingKind {
    Damage,
    Heal,
    Xp,
    LevelUp,
    Event,
    Warning,
}

#[derive(Clone, Debug, Serialize)]
pub struct FloatingMessage {
    pub id: u32,
    pub text: String,
    pub kind: FloatingKind,
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub ttl: f32,
    pub vy: f32,
}

#[derive(Clone, Debug)]
struct FloatingMessageInner {
    id: u32,
    text: String,
    kind: FloatingKind,
    world_pos: Vec2,
    offset_y: f32,
    age: f32,
    ttl: f32,
    vy: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlashAction {
    pub id: String,
    pub label: String,
    /// Client-handled action name (e.g. dismiss, fullscreen, request_landscape, open_menu, open_controls).
    pub action: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct FlashMessage {
    pub id: u32,
    pub title: String,
    pub text: String,
    pub actions: Vec<FlashAction>,
    pub dismissible: bool,
    pub age: f32,
    pub ttl: f32,
}

#[derive(Clone, Debug)]
struct FlashMessageInner {
    id: u32,
    title: String,
    text: String,
    actions: Vec<FlashAction>,
    dismissible: bool,
    age: f32,
    ttl: f32,
}

#[derive(Clone, Debug, Serialize)]
pub struct ConversationMessage {
    pub id: u32,
    pub entity_id: Option<u32>,
    pub text: String,
    pub x: f32,
    pub y: f32,
    pub age: f32,
    pub ttl: f32,
}

#[derive(Clone, Debug)]
struct ConversationMessageInner {
    id: u32,
    entity_id: Option<EntityId>,
    world_pos: Vec2,
    offset_y: f32,
    text: String,
    age: f32,
    ttl: f32,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct OverlayState {
    pub canvas_w: f32,
    pub canvas_h: f32,
    pub floating: Vec<FloatingMessage>,
    pub conversations: Vec<ConversationMessage>,
    pub flash: Vec<FlashMessage>,
}

#[derive(Default)]
pub struct MessageStore {
    next_id: u32,
    floating: Vec<FloatingMessageInner>,
    conversations: Vec<ConversationMessageInner>,
    flash: Vec<FlashMessageInner>,
}

impl MessageStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn clear(&mut self) {
        self.floating.clear();
        self.conversations.clear();
        self.flash.clear();
    }

    fn alloc_id(&mut self) -> u32 {
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1);
        id
    }

    pub fn spawn_floating(
        &mut self,
        text: impl Into<String>,
        kind: FloatingKind,
        entity_id: Option<EntityId>,
        world_pos: Vec2,
        ttl: f32,
    ) {
        let id = self.alloc_id();
        let _ = entity_id; // event-anchored: keep API but do not follow entity
        self.floating.push(FloatingMessageInner {
            id,
            text: text.into(),
            kind,
            world_pos,
            offset_y: -18.0,
            age: 0.0,
            ttl,
            vy: -26.0,
        });
        if self.floating.len() > 64 {
            let drop = self.floating.len() - 64;
            self.floating.drain(0..drop);
        }
    }

    pub fn spawn_conversation(
        &mut self,
        entity_id: Option<EntityId>,
        world_pos: Vec2,
        text: impl Into<String>,
        ttl: f32,
    ) {
        let id = self.alloc_id();
        self.conversations.push(ConversationMessageInner {
            id,
            entity_id,
            world_pos,
            offset_y: -34.0,
            text: text.into(),
            age: 0.0,
            ttl,
        });
        if self.conversations.len() > 16 {
            let drop = self.conversations.len() - 16;
            self.conversations.drain(0..drop);
        }
    }

    pub fn spawn_flash(
        &mut self,
        title: impl Into<String>,
        text: impl Into<String>,
        actions: Vec<FlashAction>,
        dismissible: bool,
        ttl: f32,
    ) -> u32 {
        let id = self.alloc_id();
        self.flash.push(FlashMessageInner {
            id,
            title: title.into(),
            text: text.into(),
            actions,
            dismissible,
            age: 0.0,
            ttl,
        });
        if self.flash.len() > 8 {
            let drop = self.flash.len() - 8;
            self.flash.drain(0..drop);
        }
        id
    }

    pub fn dismiss_flash(&mut self, id: u32) {
        self.flash.retain(|m| m.id != id);
    }

    pub fn update(&mut self, dt: f32) {
        for m in &mut self.floating {
            m.age += dt;
            m.offset_y += m.vy * dt;
        }
        self.floating.retain(|m| m.age < m.ttl);

        for m in &mut self.conversations {
            m.age += dt;
        }
        self.conversations.retain(|m| m.age < m.ttl);

        for m in &mut self.flash {
            m.age += dt;
        }
        self.flash.retain(|m| m.ttl <= 0.0 || m.age < m.ttl);
    }

    fn world_to_screen(camera: &GameCamera, world: Vec2) -> (f32, f32) {
        let rect = camera.effective_view_rect();
        let w = screen_width().max(1.0);
        let h = screen_height().max(1.0);
        let x = ((world.x - rect.x) / rect.w.max(0.001)) * w;
        let y = ((world.y - rect.y) / rect.h.max(0.001)) * h;
        (x, y)
    }

    fn entity_world_pos(
        previous: &WorldSnapshot,
        current: &WorldSnapshot,
        alpha: f32,
        entity_id: EntityId,
    ) -> Option<Vec2> {
        let entity = current.entities.iter().find(|e| e.id == entity_id)?;
        Some(render::interpolate_pos(previous, entity, alpha))
    }

    pub fn snapshot(
        &self,
        camera: &GameCamera,
        previous: &WorldSnapshot,
        current: &WorldSnapshot,
        alpha: f32,
    ) -> OverlayState {
        let mut floating = Vec::with_capacity(self.floating.len());
        for m in &self.floating {
            // Floating numbers stay at the event position (they float upward) and do not
            // follow the entity's current X/Y after spawn.
            let world = m.world_pos;
            let (x, y) = Self::world_to_screen(camera, Vec2::new(world.x, world.y + m.offset_y));
            floating.push(FloatingMessage {
                id: m.id,
                text: m.text.clone(),
                kind: m.kind,
                x,
                y,
                age: m.age,
                ttl: m.ttl,
                vy: m.vy,
            });
        }

        let mut conversations = Vec::with_capacity(self.conversations.len());
        for m in &self.conversations {
            let mut world = m.world_pos;
            if let Some(id) = m.entity_id {
                if let Some(pos) = Self::entity_world_pos(previous, current, alpha, id) {
                    world = pos;
                }
            }
            let (x, y) = Self::world_to_screen(camera, Vec2::new(world.x, world.y + m.offset_y));
            conversations.push(ConversationMessage {
                id: m.id,
                entity_id: m.entity_id.map(|id| id.0),
                text: m.text.clone(),
                x,
                y,
                age: m.age,
                ttl: m.ttl,
            });
        }

        let flash = self
            .flash
            .iter()
            .map(|m| FlashMessage {
                id: m.id,
                title: m.title.clone(),
                text: m.text.clone(),
                actions: m.actions.clone(),
                dismissible: m.dismissible,
                age: m.age,
                ttl: m.ttl,
            })
            .collect();

        OverlayState {
            canvas_w: screen_width().max(1.0),
            canvas_h: screen_height().max(1.0),
            floating,
            conversations,
            flash,
        }
    }
}
