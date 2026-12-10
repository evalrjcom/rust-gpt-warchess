use crate::game::Theme;
use fltk::{
    draw::{self, LineStyle},
    enums::Color,
};
use std::f32::consts::TAU;

type Point = (i32, i32);

pub const GOLD: Color = Color::from_rgb(249, 204, 106);
const AMBER: Color = Color::from_rgb(255, 149, 53);
const EMBER: Color = Color::from_rgb(221, 73, 35);
const CYAN: Color = Color::from_rgb(93, 230, 255);
const VIOLET: Color = Color::from_rgb(177, 103, 249);
const FLASH: Color = Color::from_rgb(243, 252, 255);

pub fn interval(time: f32, start: f32, end: f32) -> f32 {
    ((time - start) / (end - start)).clamp(0.0, 1.0)
}

pub fn smooth(t: f32) -> f32 {
    t * t * (3.0 - 2.0 * t)
}

pub fn lerp(from: Point, to: Point, phase: f32) -> Point {
    (
        from.0 + ((to.0 - from.0) as f32 * phase).round() as i32,
        from.1 + ((to.1 - from.1) as f32 * phase).round() as i32,
    )
}

pub fn toward(from: Point, to: Point, pixels: f32) -> Point {
    let dx = (to.0 - from.0) as f32;
    let dy = (to.1 - from.1) as f32;
    let distance = dx.hypot(dy).max(1.0);
    lerp(from, to, pixels / distance)
}

pub fn charge(theme: Theme, at: Point, cell: i32, phase: f32) {
    let radius = (cell as f32 * (0.19 + 0.23 * phase)) as i32;
    let color = match theme {
        Theme::Military => AMBER,
        Theme::Classic => GOLD,
        Theme::Robots => CYAN,
    };
    ring(at, radius, color);
    if matches!(theme, Theme::Robots) {
        for i in 0..4 {
            let angle = TAU * (i as f32 * 0.25 + phase * 0.64);
            let (x, y) = radial(at, radius as f32, angle);
            draw::draw_rect_fill(x - 1, y - 1, 3, 3, VIOLET);
        }
    }
}

pub fn projectile(theme: Theme, from: Point, to: Point, cell: i32, travel: f32) {
    let tip = lerp(from, to, travel);
    let scale = (cell / 10).max(3);
    match theme {
        Theme::Military => {
            let tail = lerp(from, to, (travel - 0.37).max(0.0));
            for i in (1..=4).rev() {
                let phase = travel - 0.07 * i as f32;
                if phase > 0.0 {
                    let smoke = lerp(from, to, phase);
                    disk(smoke, scale * (2 + i) / 4, Color::from_rgb(97, 84, 73));
                }
            }
            beam(tail, tip, scale + 2, EMBER);
            beam(lerp(tail, tip, 0.32), tip, scale, AMBER);
            beam(lerp(tail, tip, 0.62), tip, 2, GOLD);
            disk(tip, (scale * 2 / 3).max(2), EMBER);
        }
        Theme::Classic => {
            let tail = lerp(from, to, (travel - 0.25).max(0.0));
            beam(tail, tip, 2, GOLD);
            disk(tip, (scale / 2).max(2), FLASH);
        }
        Theme::Robots => {
            beam(from, tip, scale + 5, Color::from_rgb(48, 103, 201));
            beam(from, tip, scale, CYAN);
            beam(from, tip, 2, FLASH);
            disk(tip, scale + 1, VIOLET);
            disk(tip, 2, FLASH);
        }
    }
}

pub fn impact(theme: Theme, center: Point, cell: i32, phase: f32) {
    let cell = cell as f32;
    let spread = cell * (0.16 + 0.53 * smooth(phase));
    let glow = (cell * 0.22 * (1.0 - phase)).max(1.0) as i32;
    match theme {
        Theme::Military => {
            for i in 0..8 {
                let angle = TAU * (i as f32 / 8.0 + 0.06);
                let smoke = radial(center, spread * 0.58, angle);
                let radius = (cell * (0.09 + 0.07 * phase) * (1.0 - phase)).max(1.0) as i32;
                disk(smoke, radius, Color::from_rgb(91, 79, 69));
                let tip = radial(center, spread * (0.84 + 0.11 * (i % 3) as f32), angle);
                beam(radial(center, spread * 0.65, angle), tip, 2, AMBER);
            }
            ring(center, spread as i32, EMBER);
            if phase < 0.55 {
                disk(center, glow + 3, AMBER);
                disk(center, glow / 2 + 1, GOLD);
            }
        }
        Theme::Classic => {
            ring(center, (spread * 0.78) as i32, GOLD);
            if phase < 0.45 {
                ring(center, (spread * 0.54) as i32, FLASH);
            }
        }
        Theme::Robots => {
            ring(center, spread as i32, CYAN);
            ring(center, (spread * 0.68) as i32, VIOLET);
            for i in 0..12 {
                let angle = TAU * (i as f32 / 12.0 + 0.12);
                let (x, y) = radial(center, spread * (0.69 + 0.13 * (i % 4) as f32), angle);
                let color = if i % 2 == 0 { CYAN } else { VIOLET };
                let side = (cell * (0.06 + 0.04 * (i % 3) as f32) * (1.0 - phase)) as i32 + 1;
                draw::draw_rect_fill(x - side / 2, y - side / 2, side, side, color);
            }
            if phase < 0.50 {
                let (x, y) = center;
                let arm = (spread * 0.75) as i32;
                beam((x - arm, y), (x + arm, y), 2, CYAN);
                beam((x, y - arm), (x, y + arm), 2, CYAN);
                disk(center, glow, FLASH);
            }
        }
    }
}

fn radial(center: Point, radius: f32, angle: f32) -> Point {
    (
        center.0 + (radius * angle.cos()) as i32,
        center.1 + (radius * angle.sin()) as i32,
    )
}

fn ring((x, y): Point, radius: i32, color: Color) {
    draw::set_draw_color(color);
    draw::draw_arc(x - radius, y - radius, 2 * radius, 2 * radius, 0.0, 360.0);
}

pub fn disk((x, y): Point, radius: i32, color: Color) {
    draw::set_draw_color(color);
    draw::draw_pie(x - radius, y - radius, 2 * radius, 2 * radius, 0.0, 360.0);
}

fn beam(a: Point, b: Point, width: i32, color: Color) {
    draw::set_draw_color(color);
    draw::set_line_style(LineStyle::Solid | LineStyle::CapRound, width);
    draw::draw_line(a.0, a.1, b.0, b.1);
    draw::set_line_style(LineStyle::Solid, 0);
}
