//! Visual do Shout (projétil de onda sonora).

use enzo_core::snapshot::EntitySnapshot;
use macroquad::prelude::*;

use crate::sprites::Sprites;

pub fn draw_projectile(_sprites: &Sprites, entity: &EntitySnapshot, pos: Vec2, time: f32) {
    let w = entity.size.x.max(8.0);
    let h = entity.size.y.max(8.0);
    let dir = if entity.facing >= 0 { 1.0 } else { -1.0 };
    let pulse = 0.8 + (time * 18.0 + pos.y * 0.1).sin().abs() * 0.4;
    let color = Color::from_rgba(255, 235, 140, (190.0 * pulse) as u8);
    let core = Color::from_rgba(255, 250, 210, (230.0 * pulse) as u8);

    // Wave arc
    let cx = pos.x + w * 0.5;
    let cy = pos.y + h * 0.5;
    draw_line(cx - dir * 2.0, cy - h * 0.8, cx + dir * 3.0, cy, 2.0, core);
    draw_line(cx + dir * 3.0, cy, cx - dir * 2.0, cy + h * 0.8, 2.0, core);
    draw_line(
        cx - dir * 5.0,
        cy - h * 0.55,
        cx - dir * 1.0,
        cy,
        1.5,
        color,
    );
    draw_line(
        cx - dir * 1.0,
        cy,
        cx - dir * 5.0,
        cy + h * 0.55,
        1.5,
        color,
    );
    draw_circle(cx, cy, 2.0, core);
}
