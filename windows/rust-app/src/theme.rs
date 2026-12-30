//! Visual theme for NeedleDive: gunmetal and brushed steel with crimson energy accents,
//! plus the floating orb's red-vapor / power-emission renderer. The look is inspired by
//! sleek rogue-AI armour, without copying any specific character artwork.

use eframe::egui::{self, Color32, CornerRadius, Pos2, Stroke};

/// Primary crimson energy color.
pub const ACCENT: Color32 = Color32::from_rgb(214, 28, 46);
/// Hot ember core color used for glows and highlights.
pub const ACCENT_HOT: Color32 = Color32::from_rgb(255, 96, 64);
/// Main body text on metal.
pub const STEEL_TEXT: Color32 = Color32::from_rgb(206, 214, 222);
/// Deepest gunmetal, used for panels behind content.
pub const GUNMETAL: Color32 = Color32::from_rgb(16, 19, 23);
/// Raised metal plate color (buttons, groups).
pub const PANEL: Color32 = Color32::from_rgb(29, 34, 40);
/// Hovered raised metal.
pub const PANEL_HOVER: Color32 = Color32::from_rgb(42, 49, 58);
/// Bevel / edge line color.
pub const EDGE: Color32 = Color32::from_rgb(74, 85, 98);

pub fn apply(ctx: &egui::Context) {
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(STEEL_TEXT);
    v.panel_fill = GUNMETAL;
    v.window_fill = PANEL;
    v.window_stroke = Stroke::new(1.0_f32, EDGE);
    v.window_corner_radius = CornerRadius::same(6);
    v.menu_corner_radius = CornerRadius::same(4);
    v.faint_bg_color = Color32::from_rgb(23, 27, 32);
    v.extreme_bg_color = Color32::from_rgb(10, 12, 15);
    v.code_bg_color = Color32::from_rgb(10, 12, 15);
    v.hyperlink_color = ACCENT_HOT;
    v.warn_fg_color = Color32::from_rgb(255, 176, 64);
    v.error_fg_color = ACCENT_HOT;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(214, 28, 46, 190);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT_HOT);
    v.button_frame = true;

    let radius = CornerRadius::same(3);
    v.widgets.noninteractive.bg_fill = PANEL;
    v.widgets.noninteractive.weak_bg_fill = PANEL;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, STEEL_TEXT);
    v.widgets.noninteractive.corner_radius = radius;

    v.widgets.inactive.bg_fill = Color32::from_rgb(20, 24, 29);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgb(34, 40, 47);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, EDGE);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(222, 228, 234));
    v.widgets.inactive.corner_radius = radius;

    v.widgets.hovered.bg_fill = Color32::from_rgb(30, 36, 43);
    v.widgets.hovered.weak_bg_fill = PANEL_HOVER;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(150, 164, 178));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(242, 246, 250));
    v.widgets.hovered.corner_radius = radius;
    v.widgets.hovered.expansion = 1.0;

    v.widgets.active.bg_fill = Color32::from_rgb(70, 20, 26);
    v.widgets.active.weak_bg_fill = Color32::from_rgb(88, 24, 32);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 236, 230));
    v.widgets.active.corner_radius = radius;

    v.widgets.open.bg_fill = Color32::from_rgb(30, 36, 43);
    v.widgets.open.weak_bg_fill = PANEL_HOVER;
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(242, 246, 250));
    v.widgets.open.corner_radius = radius;

    ctx.set_visuals(v);
}

/// Paints the brushed-metal backdrop for a full-window panel. Call at the start of the panel
/// closure, before adding widgets, so the streaks sit behind the content.
pub fn backdrop(ui: &egui::Ui) {
    let rect = ui.clip_rect();
    let painter = ui.painter().with_clip_rect(rect);

    // Vertical gunmetal gradient built from thin horizontal bands.
    let bands = 18;
    let top = Color32::from_rgb(34, 39, 46);
    let bottom = Color32::from_rgb(17, 20, 24);
    for i in 0..bands {
        let t = i as f32 / bands as f32;
        let band = egui::Rect::from_min_max(
            egui::pos2(rect.left(), rect.top() + rect.height() * t),
            egui::pos2(rect.right(), rect.top() + rect.height() * (t + 1.0 / bands as f32)),
        );
        painter.rect_filled(band, 0.0, lerp_color(top, bottom, t));
    }

    // Brushed-steel streaks: mostly horizontal, deterministic so they never shimmer.
    let count = ((rect.height() / 3.5) as u32).clamp(8, 90);
    for i in 0..count {
        let t = hash01(i, 11);
        let y = rect.top() + rect.height() * t;
        let inset = hash01(i, 23) * rect.width() * 0.18;
        let x0 = rect.left() + inset;
        let x1 = rect.right() - hash01(i, 37) * rect.width() * 0.18;
        let light = hash01(i, 41) > 0.5;
        let alpha = (4.0 + hash01(i, 53) * 9.0) as u8;
        let color = if light {
            Color32::from_rgba_unmultiplied(210, 222, 235, alpha)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, alpha + 4)
        };
        painter.line_segment(
            [egui::pos2(x0, y), egui::pos2(x1, y)],
            Stroke::new(0.6 + hash01(i, 61) * 0.5, color),
        );
    }

    // Soft diagonal sheen.
    let sheen_x = rect.left() + rect.width() * 0.24;
    painter.line_segment(
        [egui::pos2(sheen_x, rect.top()), egui::pos2(sheen_x + rect.height() * 0.35, rect.bottom())],
        Stroke::new(22.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 4)),
    );
    painter.line_segment(
        [
            egui::pos2(sheen_x + rect.height() * 0.35 + 26.0, rect.top()),
            egui::pos2(sheen_x + rect.height() * 0.70 + 26.0, rect.bottom()),
        ],
        Stroke::new(8.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 3)),
    );
}

/// Draws the crimson energy seam along the bottom of the header panel.
pub fn header_seam(ui: &egui::Ui) {
    let rect = ui.clip_rect();
    let painter = ui.painter().with_clip_rect(rect);
    let y = rect.bottom() - 1.0;
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(214, 28, 46, 46)),
    );
    painter.line_segment(
        [egui::pos2(rect.left(), y), egui::pos2(rect.right(), y)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 82, 64, 190)),
    );
}

/// Renders the orb core: layered red energy glow, rotating wire globe, vapor/smoke emitted
/// outward (heaviest while listening or working), and jagged power arcs while working.
/// The background stays fully transparent; every shape is glow, line or translucent vapor.
pub fn orb_energy(
    painter: &egui::Painter,
    center: Pos2,
    radius: f32,
    sphere: f32,
    elapsed: f32,
    state: Color32,
    listening: bool,
    working: bool,
    active: bool,
) {
    let emitting = working || listening;
    let pulse = if emitting {
        0.72 + 0.28 * (elapsed * 5.2).sin()
    } else if active {
        0.85 + 0.15 * (elapsed * 2.0).sin()
    } else {
        1.0
    };

    // Soft outer halo: several translucent rings, no solid disc.
    for (scale, alpha) in [(1.16, 10.0), (1.06, 16.0), (0.96, 24.0), (0.86, 34.0)] {
        painter.circle_filled(
            center,
            radius * scale,
            with_alpha(state, (alpha * pulse) as u8),
        );
    }

    // Red vapor / smoke: linked particles rising and swirling outward from the sphere.
    // Emission speed and spread rise sharply while working or listening.
    let puffs = 34u32;
    for i in 0..puffs {
        let h1 = hash01(i, 1);
        let h2 = hash01(i, 7);
        let h3 = hash01(i, 19);
        let speed = if emitting {
            0.55 + 0.55 * h1
        } else if active {
            0.20 + 0.22 * h1
        } else {
            0.09 + 0.10 * h1
        };
        let p = fract(elapsed * speed + h2);
        let swirl = (elapsed * (0.5 + 0.7 * h3) + h1 * std::f32::consts::TAU).sin() * 0.55;
        let angle = h3 * std::f32::consts::TAU + swirl + p * (h1 - 0.5) * 1.7;
        let spread = if emitting { 0.85 } else if active { 0.62 } else { 0.46 };
        let dist = radius * (0.40 + p * spread);
        let rise = p * p * radius * (if emitting { 0.22 } else { 0.12 });
        let pos = center
            + egui::vec2(angle.cos() * dist, angle.sin() * dist - rise);
        let fade = (1.0 - p).powf(1.6);
        let base = if working {
            150.0
        } else if listening {
            128.0
        } else if active {
            74.0
        } else {
            36.0
        };
        let alpha = (fade * base * (0.55 + 0.45 * h1)).clamp(0.0, 255.0) as u8;
        let smoke = lerp_color(Color32::from_rgb(164, 14, 28), Color32::from_rgb(255, 103, 58), p * 0.85 + h2 * 0.15);
        let size = radius * (0.075 + 0.20 * p) * (0.75 + 0.55 * h1);
        // Outer wispy veil plus denser ember center.
        painter.circle_filled(pos, size * 1.65, with_alpha(smoke, (alpha as f32 * 0.42) as u8));
        painter.circle_filled(pos, size, with_alpha(smoke, alpha));
        // A few hot sparks ride the vapor.
        if i % 5 == 0 && p > 0.12 && alpha > 24 {
            painter.circle_filled(
                pos,
                (radius * 0.028).max(1.1),
                with_alpha(ACCENT_HOT, alpha.min(215)),
            );
        }
    }

    // Power arcs: jagged crimson-white lightning leaping off the sphere while working/listening.
    if emitting {
        let arcs = 5u32;
        let bucket = (elapsed * 7.5) as u32;
        for k in 0..arcs {
            let seed = bucket.wrapping_mul(31).wrapping_add(k * 977);
            let a0 = hash01(seed, 3) * std::f32::consts::TAU;
            let reach = radius * (1.04 + 0.14 * hash01(seed, 5));
            let bend = (hash01(seed, 9) - 0.5) * 0.9;
            let mut prev = center
                + egui::vec2((a0 + bend * 0.15).cos(), (a0 + bend * 0.15).sin()) * (radius * 0.82);
            let segs = 4;
            for s in 1..=segs {
                let t = s as f32 / segs as f32;
                let jitter = if s == segs {
                    0.0
                } else {
                    (hash01(seed.wrapping_add(s * 17), 13) - 0.5) * 0.55
                };
                let ang = a0 + bend * t + jitter * t;
                let r = radius * 0.82 + (reach - radius * 0.82) * t;
                let next = center + egui::vec2(ang.cos(), ang.sin()) * r;
                painter.line_segment(
                    [prev, next],
                    Stroke::new(3.0_f32, Color32::from_rgba_unmultiplied(214, 28, 46, 70)),
                );
                painter.line_segment(
                    [prev, next],
                    Stroke::new(1.1_f32, Color32::from_rgba_unmultiplied(255, 214, 196, 210)),
                );
                prev = next;
            }
        }
    }

    // Molten core, brightest while emitting.
    let core_hot = if emitting {
        lerp_color(state, Color32::from_rgb(255, 244, 236), 0.72)
    } else if active {
        lerp_color(state, Color32::from_rgb(255, 230, 220), 0.45)
    } else {
        lerp_color(state, Color32::from_rgb(255, 210, 200), 0.22)
    };
    for (scale, alpha) in [(0.74, 34.0), (0.58, 70.0), (0.44, 130.0), (0.31, 200.0), (0.17, 235.0)] {
        let c = if scale <= 0.44 { core_hot } else { state };
        painter.circle_filled(center, radius * scale, with_alpha(c, (alpha * pulse) as u8));
    }

    // Rotating wireframe globe, faster while capturing/working.
    let angle = elapsed
        * if listening {
            4.4
        } else if working {
            3.6
        } else if active {
            1.3
        } else {
            0.5
        };
    let project = |lat: f32, lon: f32| {
        let x = lat.cos() * (lon + angle).cos();
        let y = lat.sin();
        let z = lat.cos() * (lon + angle).sin();
        center + egui::vec2(x * (sphere * 0.3867), (y * 0.96 - z * 0.28) * (sphere * 0.3867))
    };
    let bright = Color32::from_rgba_unmultiplied(250, 46, 58, 205);
    let dim = Color32::from_rgba_unmultiplied(182, 22, 40, 150);
    for i in 1..8 {
        let lat = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 8.0;
        for j in 0..16 {
            let lon = j as f32 * std::f32::consts::TAU / 16.0;
            painter.line_segment(
                [
                    project(lat, lon),
                    project(lat, lon + std::f32::consts::TAU / 16.0),
                ],
                Stroke::new(1.5_f32, bright),
            );
            painter.line_segment(
                [
                    project(lat, lon),
                    project(lat + std::f32::consts::PI / 8.0, lon + std::f32::consts::PI / 16.0),
                ],
                Stroke::new(1.0_f32, dim),
            );
        }
    }

    // Counter-rotating orbit ring with a fading energy tail: reads as spinning machinery.
    let ring_speed = if listening {
        6.0
    } else if working {
        4.6
    } else if active {
        1.8
    } else {
        0.7
    };
    let tilt = 0.38;
    let tail = 30;
    for s in 0..tail {
        let t0 = elapsed * ring_speed - s as f32 * 0.09;
        let t1 = t0 - 0.09;
        let ring = |t: f32| {
            let x = t.cos() * radius * 0.92;
            let y = t.sin() * radius * 0.92 * tilt;
            center + egui::vec2(y * 0.35 + x, y * 0.9 - x * 0.12)
        };
        let alpha = (1.0 - s as f32 / tail as f32).powi(2) * if emitting { 190.0 } else { 95.0 };
        painter.line_segment(
            [ring(t0), ring(t1)],
            Stroke::new(1.6_f32, with_alpha(ACCENT_HOT, alpha as u8)),
        );
    }
}

fn hash01(i: u32, salt: u32) -> f32 {
    let mut x = i
        .wrapping_mul(747_796_405)
        .wrapping_add(salt.wrapping_mul(2_891_336_453));
    x ^= x >> 16;
    x = x.wrapping_mul(2_246_822_519);
    x ^= x >> 13;
    x = x.wrapping_mul(3_266_489_917);
    x ^= x >> 16;
    (x & 0x00ff_ffff) as f32 / 16_777_215.0
}

fn fract(v: f32) -> f32 {
    v - v.floor()
}

fn with_alpha(c: Color32, alpha: u8) -> Color32 {
    Color32::from_rgba_unmultiplied(c.r(), c.g(), c.b(), alpha)
}

fn lerp_color(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    Color32::from_rgba_unmultiplied(
        (a.r() as f32 + (b.r() as f32 - a.r() as f32) * t) as u8,
        (a.g() as f32 + (b.g() as f32 - a.g() as f32) * t) as u8,
        (a.b() as f32 + (b.b() as f32 - a.b() as f32) * t) as u8,
        255,
    )
}
