//! Animation and drawing for the playable Enzo character (rig/layer composition).

use enzo_core::entities::AnimationState;
use enzo_core::snapshot::{EntitySnapshot, PlayerSnapshot};
use macroquad::prelude::*;

use crate::sprites::Sprites;

use super::super::skills;
use super::compositor;

pub fn draw(
    sprites: &Sprites,
    entity: &EntitySnapshot,
    player: &PlayerSnapshot,
    pos: Vec2,
    time: f32,
) {
    let size = vec2(entity.size.x, entity.size.y);
    let center = pos + size * 0.5;
    let foot = vec2(center.x, pos.y + size.y);
    let anim = entity.animation;

    if anim.farming || anim.is_sixseven() {
        let pulse = 0.5 + 0.5 * (time * 8.0).sin();
        draw_ellipse(
            center.x,
            center.y + 4.0,
            38.0 + pulse * 6.0,
            30.0 + pulse * 5.0,
            0.0,
            Color::from_rgba(94, 242, 255, 28),
        );
    }

    let blink = entity.iframes > 0.0 && (time * 24.0) as i32 % 2 == 0 && !anim.is_dead();
    let tint = if blink {
        Color::from_rgba(255, 255, 255, 90)
    } else if anim.is_dead() {
        Color::from_rgba(220, 220, 240, 180)
    } else {
        WHITE
    };

    let mut flip = entity.facing < 0;
    let clip = clip_name(entity, anim);
    let climb_still = anim.pose == enzo_core::entities::LocomotionPose::Climb
        && entity.vel.x.abs() <= 4.0
        && entity.vel.y.abs() <= 4.0
        && anim.action == enzo_core::entities::ActionPose::None;
    let fly_still = anim.pose == enzo_core::entities::LocomotionPose::Fly
        && entity.vel.x.abs() <= 8.0
        && entity.vel.y.abs() <= 8.0
        && anim.action == enzo_core::entities::ActionPose::None;
    let fly_moving = anim.pose == enzo_core::entities::LocomotionPose::Fly && !fly_still;
    let anim_time = if climb_still || fly_still {
        0.0
    } else if fly_moving {
        0.20 // frame 1: arms open while moving
    } else {
        time
    };
    let rotation = if anim.pose == enzo_core::entities::LocomotionPose::Fly {
        if entity.vel.x.abs() > 8.0 {
            flip = entity.vel.x < 0.0;
        }
        let dx = entity.vel.x.clamp(-260.0, 260.0) / 260.0;
        let dy = entity.vel.y.clamp(-260.0, 260.0) / 260.0;
        // Incline toward heading direction (more dynamic when moving).
        let mag = (dx * dx + dy * dy).sqrt().clamp(0.0, 1.0);
        let tilt = (dy * 0.35 + dx.abs() * 0.10) * mag;
        tilt.clamp(-0.55, 0.55) * if flip { -1.0 } else { 1.0 }
    } else {
        0.0
    };
    // Draw cape behind character (lower index).
    if let Some(pre) = sprites.rig_frame("enzo", clip, anim_time) {
        let dest = pre.dest_for_foot(foot.x, foot.y);
        compositor::draw_equipped_layers_behind_rig_rot(
            sprites,
            player,
            Some(pre.source),
            dest,
            flip,
            tint,
            rotation,
        );
    }
    let frame = sprites.draw_enzo_rig(
        clip,
        anim_time,
        foot,
        flip,
        tint,
        player.visual_profile,
        anim.is_dead(),
        entity.iframes,
        entity.id.0,
        rotation,
    );
    if let Some(frame) = frame {
        let dest = frame.dest_for_foot(foot.x, foot.y);
        compositor::draw_equipped_layers_rig_rot(
            sprites,
            player,
            Some(frame.source),
            dest,
            flip,
            tint,
            rotation,
        );
    }

    // Attack/skill overlays.
    skills::draw_player_overlays(sprites, entity, player, center);
}

fn clip_name(entity: &EntitySnapshot, anim: AnimationState) -> &'static str {
    use enzo_core::entities::{ActionPose, LocomotionPose, SixSevenHand};

    let swimming = anim.pose == LocomotionPose::Swim;
    let moving = entity.vel.x.abs() > 8.0 || entity.vel.y.abs() > 8.0;

    if swimming {
        // Use normal action sprites underwater; only movement uses swim clips.
        if anim.action != ActionPose::None {
            return anim.clip_name();
        }
        return if moving { "swim" } else { "swim_idle" };
    }

    if matches!(anim.pose, LocomotionPose::Crouch | LocomotionPose::Crawl) {
        if let ActionPose::SixSeven(hand) = anim.action {
            return match hand {
                SixSevenHand::A => "crouch_sixseven_a",
                SixSevenHand::B => "crouch_sixseven_b",
            };
        }
    }

    anim.clip_name()
}
