//! Render de itens no mundo (lazy, modular per-item assets).

use enzo_core::snapshot::EntitySnapshot;
use macroquad::prelude::*;

use crate::sprites::Sprites;

fn item_aura_radius(size: Vec2) -> f32 {
    // Scale aura from the item hitbox so small and large items keep a proportional glow.
    (size.x.max(size.y) * 0.6).clamp(10.0, 40.0)
}

pub fn draw(sprites: &Sprites, entity: &EntitySnapshot, pos: Vec2, time: f32) {
    let Some(data) = entity.item.as_ref() else {
        return;
    };
    let size = vec2(entity.size.x, entity.size.y);
    let bob = (time * 3.0 + entity.id.0 as f32).sin() * 2.0;
    let center = pos + size * 0.5 + vec2(0.0, bob);
    let mut alpha: f32 = 1.0;
    if data.despawn_timer > 0.0 && data.despawn_timer <= 5.0 {
        let blink_hz = if data.despawn_timer <= 2.0 { 10.0 } else { 5.0 };
        let on = ((time * blink_hz).fract() * 2.0) < 1.0;
        if !on {
            alpha = 0.15;
        }
    }
    let glow_r = item_aura_radius(size);
    draw_circle(
        center.x,
        center.y,
        glow_r,
        Color::from_rgba(246, 196, 69, (30.0 * alpha) as u8),
    );
    sprites.draw_item_world(
        data.kind,
        Rect::new(pos.x, pos.y + bob, size.x, size.y),
        Color::new(1.0, 1.0, 1.0, alpha),
    );
}

#[cfg(test)]
mod tests {
    use enzo_core::entities::ItemKind;

    #[test]
    fn all_item_kinds_have_stable_ids() {
        for kind in ItemKind::ALL {
            assert!(!kind.id().is_empty());
        }
    }
}
