//! Visual theme for NeedleDive: gunmetal and brushed steel with crimson energy accents,
//! plus the floating orb's red-vapor / power-emission renderer. The look is inspired by
//! sleek rogue-AI armour, without copying any specific character artwork.

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Pos2, Rect,
    RichText, Shape, Stroke, TextStyle,
};

/// Primary crimson energy color.
pub const ACCENT: Color32 = Color32::from_rgb(214, 28, 46);
/// Hot ember core color used for glows and highlights.
pub const ACCENT_HOT: Color32 = Color32::from_rgb(255, 96, 64);
/// Main body text on metal.
pub const STEEL_TEXT: Color32 = Color32::from_rgb(206, 214, 222);
/// Bright chrome used for headings and the wordmark.
pub const CHROME: Color32 = Color32::from_rgb(226, 232, 238);
/// Muted steel for hints, captions and inactive tabs.
pub const STEEL_DIM: Color32 = Color32::from_rgb(128, 142, 158);
/// Deepest gunmetal: the window's base colour.
pub const GUNMETAL: Color32 = Color32::from_rgb(12, 15, 19);
/// Bevel / edge line color.
pub const EDGE: Color32 = Color32::from_rgb(66, 78, 92);

/// Windows ships the DIN-style Bahnschrift face; it reads as industrial HUD text. If it is
/// missing the egui default font is kept, so nothing breaks.
fn install_fonts(ctx: &egui::Context) {
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    let path = std::path::Path::new(&windir).join("Fonts").join("bahnschrift.ttf");
    let Ok(bytes) = std::fs::read(&path) else {
        return;
    };
    let mut fonts = FontDefinitions::default();
    fonts
        .font_data
        .insert("bahnschrift".to_owned(), FontData::from_owned(bytes).into());
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "bahnschrift".to_owned());
    ctx.set_fonts(fonts);
}

pub fn apply(ctx: &egui::Context) {
    install_fonts(ctx);
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(STEEL_TEXT);
    // Panels are transparent: the window's world layer (see `world`) shows through them, and
    // every raised surface is a translucent glass pane laid over it.
    v.panel_fill = Color32::TRANSPARENT;
    v.window_fill = Color32::from_rgba_unmultiplied(20, 24, 30, 238);
    v.window_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(190, 205, 222, 72));
    v.window_corner_radius = CornerRadius::same(6);
    v.window_shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(150),
    };
    v.menu_corner_radius = CornerRadius::same(4);
    v.faint_bg_color = Color32::from_rgba_unmultiplied(255, 255, 255, 6);
    v.extreme_bg_color = Color32::from_rgba_unmultiplied(6, 8, 11, 175);
    v.code_bg_color = Color32::from_rgba_unmultiplied(6, 8, 11, 175);
    v.hyperlink_color = ACCENT_HOT;
    v.warn_fg_color = Color32::from_rgb(255, 176, 64);
    v.error_fg_color = ACCENT_HOT;
    v.selection.bg_fill = Color32::from_rgba_unmultiplied(214, 28, 46, 170);
    v.selection.stroke = Stroke::new(1.0_f32, ACCENT_HOT);
    v.button_frame = true;

    let radius = CornerRadius::same(3);
    let rim = Color32::from_rgba_unmultiplied(184, 200, 216, 70);
    let quiet = Color32::from_rgba_unmultiplied(30, 36, 45, 110);
    v.widgets.noninteractive.bg_fill = quiet;
    v.widgets.noninteractive.weak_bg_fill = quiet;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0_f32, rim);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0_f32, STEEL_TEXT);
    v.widgets.noninteractive.corner_radius = radius;

    v.widgets.inactive.bg_fill = Color32::from_rgba_unmultiplied(36, 43, 54, 128);
    v.widgets.inactive.weak_bg_fill = Color32::from_rgba_unmultiplied(44, 52, 64, 128);
    v.widgets.inactive.bg_stroke = Stroke::new(1.0_f32, rim);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(222, 228, 234));
    v.widgets.inactive.corner_radius = radius;

    v.widgets.hovered.bg_fill = Color32::from_rgba_unmultiplied(62, 74, 90, 176);
    v.widgets.hovered.weak_bg_fill = Color32::from_rgba_unmultiplied(70, 82, 99, 176);
    v.widgets.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 120, 96, 170));
    v.widgets.hovered.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(246, 248, 250));
    v.widgets.hovered.corner_radius = radius;
    v.widgets.hovered.expansion = 1.0;

    v.widgets.active.bg_fill = Color32::from_rgba_unmultiplied(116, 26, 36, 206);
    v.widgets.active.weak_bg_fill = Color32::from_rgba_unmultiplied(128, 30, 40, 206);
    v.widgets.active.bg_stroke = Stroke::new(1.0_f32, ACCENT_HOT);
    v.widgets.active.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(255, 236, 230));
    v.widgets.active.corner_radius = radius;

    v.widgets.open.bg_fill = Color32::from_rgba_unmultiplied(48, 58, 72, 180);
    v.widgets.open.weak_bg_fill = Color32::from_rgba_unmultiplied(56, 67, 83, 180);
    v.widgets.open.bg_stroke = Stroke::new(1.0_f32, ACCENT);
    v.widgets.open.fg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(246, 248, 250));
    v.widgets.open.corner_radius = radius;

    let mut style = (*ctx.style()).clone();
    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(10.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    style.text_styles.insert(TextStyle::Heading, FontId::proportional(24.0));
    style.text_styles.insert(TextStyle::Body, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Button, FontId::proportional(15.0));
    style.text_styles.insert(TextStyle::Small, FontId::proportional(12.5));
    ctx.set_style(style);
}

/// Outline of a chamfered (cut-corner) rectangle, clockwise from the top-left cut.
fn chamfer_points(rect: Rect, cut: f32) -> Vec<Pos2> {
    let (l, t, r, b) = (rect.left(), rect.top(), rect.right(), rect.bottom());
    vec![
        Pos2::new(l + cut, t),
        Pos2::new(r - cut, t),
        Pos2::new(r, t + cut),
        Pos2::new(r, b - cut),
        Pos2::new(r - cut, b),
        Pos2::new(l + cut, b),
        Pos2::new(l, b - cut),
        Pos2::new(l, t + cut),
    ]
}

/// Blends two colours channel by channel, alpha included, so translucent glass can fade.
fn lerp_rgba(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let mix = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_unmultiplied(mix(ar, br), mix(ag, bg), mix(ab, bb), mix(aa, ba))
}

/// A vertical gradient filling a convex polygon, as one mesh. Each corner takes the colour for
/// its height and triangles interpolate linearly, so the ramp comes out exact.
fn gradient_polygon(points: &[Pos2], top_y: f32, bottom_y: f32, top: Color32, bottom: Color32) -> Shape {
    let count = points.len().max(1) as f32;
    let centre_x = points.iter().map(|p| p.x).sum::<f32>() / count;
    let centre_y = points.iter().map(|p| p.y).sum::<f32>() / count;
    let span = (bottom_y - top_y).max(1.0);
    let shade = |y: f32| lerp_rgba(top, bottom, (y - top_y) / span);
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(Pos2::new(centre_x, centre_y), shade(centre_y));
    for p in points {
        mesh.colored_vertex(*p, shade(p.y));
    }
    let n = points.len() as u32;
    for i in 0..n {
        mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n);
    }
    Shape::mesh(mesh)
}

/// A chamfered glass pane: a translucent top-lit gradient, a sheen along the top edge, a rim
/// light just inside the outline and a fine outline. Every colour is translucent, so the world
/// layer and the orb's aura show through.
fn glass_pane(rect: Rect, cut: f32, top: Color32, bottom: Color32, edge: Color32) -> Vec<Shape> {
    let outline = chamfer_points(rect, cut);
    let mut shapes = vec![gradient_polygon(&outline, rect.top(), rect.bottom(), top, bottom)];

    // Sheen: a bright hairline along the top edge that fades toward both ends.
    let steps = 24;
    let (x0, x1) = (rect.left() + cut, rect.right() - cut);
    let y = rect.top() + 0.75;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let fade = 1.0 - (2.0 * (0.5 - (t0 + t1) * 0.5)).abs();
        let alpha = (fade.powf(1.2) * 96.0) as u8;
        shapes.push(Shape::line_segment(
            [Pos2::new(x0 + (x1 - x0) * t0, y), Pos2::new(x0 + (x1 - x0) * t1, y)],
            Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, alpha)),
        ));
    }

    // Rim light just inside the outline, then the outline itself.
    shapes.push(Shape::convex_polygon(
        chamfer_points(rect.shrink(1.5), (cut - 1.5).max(1.0)),
        Color32::TRANSPARENT,
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 14)),
    ));
    shapes.push(Shape::convex_polygon(
        outline,
        Color32::TRANSPARENT,
        Stroke::new(1.0_f32, edge),
    ));
    shapes
}

/// A soft radial glow: full `peak` strength at `inner`, fading quadratically to nothing at
/// `outer`. A fan of rings whose alpha falls off reads as light rather than a hard disc. With an
/// `inner` of zero it is a disc of light (see `aura`); a larger one starts a halo at a small orb's
/// edge and stops inside its window.
pub fn glow(centre: Pos2, inner: f32, outer: f32, color: Color32, peak: f32) -> Shape {
    use std::f32::consts::TAU;
    const RINGS: usize = 12;
    const SEGS: usize = 64;
    let colour_at = |t: f32| {
        let a = (peak * (1.0 - t).powi(2) * 255.0).clamp(0.0, 255.0) as u8;
        Color32::from_rgba_unmultiplied(color.r(), color.g(), color.b(), a)
    };
    // Ring k sits k/RINGS of the way from `inner` to `outer`.
    let mut mesh = egui::Mesh::default();
    for k in 0..=RINGS {
        let t = k as f32 / RINGS as f32;
        let r = inner + (outer - inner) * t;
        for s in 0..SEGS {
            let a = s as f32 / SEGS as f32 * TAU;
            mesh.colored_vertex(centre + egui::vec2(a.cos(), a.sin()) * r, colour_at(t));
        }
    }
    for k in 0..RINGS {
        let near = (k * SEGS) as u32;
        let far = ((k + 1) * SEGS) as u32;
        for s in 0..SEGS {
            let (s0, s1) = (s as u32, ((s + 1) % SEGS) as u32);
            mesh.add_triangle(near + s0, far + s0, far + s1);
            mesh.add_triangle(near + s0, far + s1, near + s1);
        }
    }
    Shape::mesh(mesh)
}

/// A soft disc of light that fades to nothing at `radius`: the Voice tab's orb aura.
pub fn aura(centre: Pos2, radius: f32, color: Color32, peak: f32) -> Shape {
    glow(centre, 0.0, radius, color, peak)
}

/// Paints the window's base layer once, behind every panel: a gunmetal gradient and a fine
/// instrument grid. The panels are transparent, so this layer and the glass above it are what
/// shows. The orb's red aura is drawn by the Voice tab, not here. The compact orb does not use
/// this layer, because its window must stay transparent.
pub fn world(ctx: &egui::Context) {
    let rect = ctx.screen_rect();
    let painter = ctx.layer_painter(egui::LayerId::background());
    let corners = vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    painter.add(gradient_polygon(
        &corners,
        rect.top(),
        rect.bottom(),
        Color32::from_rgb(31, 36, 44),
        Color32::from_rgb(10, 12, 16),
    ));
    // Fine instrument grid, very low contrast.
    let step = 34.0;
    let grid = Color32::from_rgba_unmultiplied(150, 170, 190, 6);
    let mut x = rect.left() + step * 0.5;
    while x < rect.right() {
        painter.line_segment(
            [Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())],
            Stroke::new(1.0_f32, grid),
        );
        x += step;
    }
    let mut y = rect.top() + step * 0.5;
    while y < rect.bottom() {
        painter.line_segment(
            [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
            Stroke::new(1.0_f32, grid),
        );
        y += step;
    }
}

/// Translucent glass strip for the header and status bar: a faint lit top that fades into the
/// dark, with a hairline along its upper edge.
pub fn glass_bar(ui: &egui::Ui) {
    let rect = ui.clip_rect();
    let painter = ui.painter().with_clip_rect(rect);
    let corners = vec![rect.left_top(), rect.right_top(), rect.right_bottom(), rect.left_bottom()];
    painter.add(gradient_polygon(
        &corners,
        rect.top(),
        rect.bottom(),
        Color32::from_rgba_unmultiplied(58, 68, 82, 120),
        Color32::from_rgba_unmultiplied(12, 15, 19, 150),
    ));
    let y = rect.top() + 0.5;
    painter.line_segment(
        [Pos2::new(rect.left(), y), Pos2::new(rect.right(), y)],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 24)),
    );
}

/// Crimson energy seam along the bottom of the header: a bright core that fades at both ends.
pub fn header_seam(ui: &egui::Ui) {
    let rect = ui.clip_rect();
    let painter = ui.painter().with_clip_rect(rect);
    let y = rect.bottom() - 1.0;
    let (left, right) = (rect.left(), rect.right());
    let steps = 48;
    for i in 0..steps {
        let t0 = i as f32 / steps as f32;
        let t1 = (i + 1) as f32 / steps as f32;
        let fade = 1.0 - (2.0 * (0.5 - (t0 + t1) * 0.5)).abs();
        let alpha = (fade.powf(1.5) * 200.0) as u8;
        painter.line_segment(
            [
                Pos2::new(left + (right - left) * t0, y),
                Pos2::new(left + (right - left) * t1, y),
            ],
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 82, 64, alpha)),
        );
    }
}

/// A raised glass plate: a translucent chamfered pane with a lit top edge. Content is laid out
/// inside it, and the pane is painted behind that content.
pub fn plate<R>(ui: &mut egui::Ui, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    let slot = ui.painter().add(Shape::Noop);
    let inner = egui::Frame::NONE
        .inner_margin(egui::Margin::same(12))
        .show(ui, add);
    let rect = inner.response.rect;
    ui.painter().set(
        slot,
        Shape::Vec(glass_pane(
            rect,
            10.0,
            Color32::from_rgba_unmultiplied(50, 60, 72, 150),
            Color32::from_rgba_unmultiplied(16, 20, 26, 170),
            Color32::from_rgba_unmultiplied(184, 200, 216, 64),
        )),
    );
    inner.inner
}

/// Section heading: a crimson marker, uppercase chrome title and a fading hairline.
pub fn section(ui: &mut egui::Ui, title: &str) {
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        let (marker, _) = ui.allocate_exact_size(egui::vec2(4.0, 15.0), egui::Sense::hover());
        ui.painter().rect_filled(marker, 1.0, ACCENT_HOT);
        ui.label(RichText::new(title.to_uppercase()).size(14.0).strong().color(CHROME));
    });
    let (line, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    let painter = ui.painter();
    painter.line_segment(
        [line.left_center(), line.right_center()],
        Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(214, 28, 46, 110)),
    );
    ui.add_space(4.0);
}

/// Top-bar navigation tab: a chamfered plate that lights up with a crimson underline when
/// selected. Returns the click response.
pub fn tab(ui: &mut egui::Ui, label: &str, selected: bool) -> egui::Response {
    let color = if selected {
        Color32::from_rgb(255, 236, 230)
    } else {
        STEEL_DIM
    };
    let galley = ui.painter().layout_no_wrap(
        label.to_uppercase(),
        FontId::proportional(14.0),
        color,
    );
    let size = galley.size() + egui::vec2(28.0, 14.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    let hovered = response.hovered();
    let (top, bottom, edge) = if selected {
        (
            Color32::from_rgba_unmultiplied(150, 34, 44, 190),
            Color32::from_rgba_unmultiplied(76, 16, 24, 200),
            ACCENT_HOT,
        )
    } else if hovered {
        (
            Color32::from_rgba_unmultiplied(70, 82, 98, 160),
            Color32::from_rgba_unmultiplied(30, 36, 45, 160),
            Color32::from_rgba_unmultiplied(220, 140, 128, 170),
        )
    } else {
        (
            Color32::from_rgba_unmultiplied(48, 56, 68, 125),
            Color32::from_rgba_unmultiplied(18, 22, 28, 140),
            Color32::from_rgba_unmultiplied(184, 200, 216, 70),
        )
    };
    let painter = ui.painter();
    painter.extend(glass_pane(rect, 7.0, top, bottom, edge));
    if selected {
        let y = rect.bottom() - 2.0;
        painter.line_segment(
            [
                Pos2::new(rect.left() + 7.0, y),
                Pos2::new(rect.right() - 7.0, y),
            ],
            Stroke::new(2.0_f32, ACCENT_HOT),
        );
    }
    painter.galley(rect.center() - galley.size() * 0.5, galley, color);
    response.on_hover_cursor(egui::CursorIcon::PointingHand)
}

/// Brand mark: a chamfered crimson core beside the two-tone wordmark.
pub fn brand(ui: &mut egui::Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
    let c = rect.center();
    let diamond = |r: f32| {
        vec![
            Pos2::new(c.x, c.y - r),
            Pos2::new(c.x + r, c.y),
            Pos2::new(c.x, c.y + r),
            Pos2::new(c.x - r, c.y),
        ]
    };
    let painter = ui.painter();
    painter.add(Shape::convex_polygon(
        diamond(13.0),
        Color32::from_rgba_unmultiplied(214, 28, 46, 60),
        Stroke::NONE,
    ));
    painter.add(Shape::convex_polygon(
        diamond(9.0),
        ACCENT,
        Stroke::new(1.0_f32, ACCENT_HOT),
    ));
    painter.add(Shape::convex_polygon(
        diamond(3.5),
        Color32::from_rgb(255, 196, 176),
        Stroke::NONE,
    ));
    ui.add_space(2.0);
    ui.label(RichText::new("NEEDLE").size(20.0).strong().color(CHROME));
    ui.label(RichText::new("DIVE").size(20.0).strong().color(ACCENT_HOT));
}

/// Small status lamp. It breathes while `pulse` is set (listening, working).
pub fn status_light(ui: &mut egui::Ui, color: Color32, pulse: bool) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(14.0, 14.0), egui::Sense::hover());
    let t = ui.input(|i| i.time) as f32;
    let k = if pulse {
        0.7 + 0.3 * (t * 6.0).sin().abs()
    } else {
        1.0
    };
    let c = rect.center();
    let painter = ui.painter();
    painter.circle_filled(c, 7.0, with_alpha(color, (40.0 * k) as u8));
    painter.circle_filled(c, 4.5, with_alpha(color, (150.0 * k) as u8));
    painter.circle_filled(c, 2.8, color);
    if pulse {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(40));
    }
}

/// Corner brackets that frame the working area, like a HUD viewport.
pub fn hud_corners(ui: &egui::Ui) {
    let clip = ui.clip_rect();
    let frame = clip.shrink(6.0);
    let painter = ui.painter().with_clip_rect(clip);
    let stroke = Stroke::new(1.5_f32, with_alpha(ACCENT, 165));
    let len = 18.0;
    for (corner, dx, dy) in [
        (frame.left_top(), 1.0, 1.0),
        (frame.right_top(), -1.0, 1.0),
        (frame.left_bottom(), 1.0, -1.0),
        (frame.right_bottom(), -1.0, -1.0),
    ] {
        painter.line_segment([corner, corner + egui::vec2(dx * len, 0.0)], stroke);
        painter.line_segment([corner, corner + egui::vec2(0.0, dy * len)], stroke);
    }
}

/// Precision dial of ticks around the voice orb. A bright sweep runs around it while the
/// assistant is active, and it idles slowly otherwise.
pub fn dial(painter: &egui::Painter, center: Pos2, radius: f32, elapsed: f32, active: bool) {
    use std::f32::consts::TAU;
    let ticks = 72;
    let head = (elapsed * if active { 1.6 } else { 0.35 }).rem_euclid(TAU);
    let base = if active { 90.0 } else { 44.0 };
    for i in 0..ticks {
        let a = i as f32 / ticks as f32 * TAU;
        let major = i % 6 == 0;
        let len = radius * if major { 0.10 } else { 0.05 };
        let dir = egui::vec2(a.cos(), a.sin());
        let outer = center + dir * radius;
        let inner = center + dir * (radius - len);
        // Brightness trails behind the sweep head.
        let behind = (head - a).rem_euclid(TAU);
        let glow = (1.0 - behind / 1.6).clamp(0.0, 1.0).powi(2);
        let alpha = (base + glow * 160.0).clamp(0.0, 255.0) as u8;
        let color = lerp_color(Color32::from_rgb(120, 134, 150), ACCENT_HOT, glow);
        painter.line_segment(
            [inner, outer],
            Stroke::new(if major { 1.6_f32 } else { 1.0_f32 }, with_alpha(color, alpha)),
        );
    }
    painter.circle_stroke(
        center,
        radius,
        Stroke::new(0.8_f32, with_alpha(EDGE, 120)),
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
        0.82 + 0.18 * (elapsed * 5.2).sin()
    } else if active {
        0.9 + 0.1 * (elapsed * 2.0).sin()
    } else {
        1.0
    };
    // Energy level: idle is a calm dark-glass ember; energy only really blooms while listening/working.
    let energy = if emitting {
        1.0
    } else if active {
        0.55
    } else {
        0.30
    };

    // Barely-there outer halo, no solid disc.
    for (scale, alpha) in [(1.14, 7.0), (1.04, 12.0), (0.95, 20.0)] {
        painter.circle_filled(
            center,
            radius * scale,
            with_alpha(state, (alpha * (0.4 + 0.6 * energy) * pulse) as u8),
        );
    }
    // Dark translucent glass body gives the orb depth without an opaque badge.
    painter.circle_filled(
        center,
        radius * 0.94,
        Color32::from_rgba_unmultiplied(8, 10, 14, (60.0 + 55.0 * energy) as u8),
    );

    // Red vapor / smoke: linked particles rising and swirling outward from the sphere.
    // Emission speed and spread rise sharply while working or listening.
    let puffs = 26u32;
    for i in 0..puffs {
        let h1 = hash01(i, 1);
        let h2 = hash01(i, 7);
        let h3 = hash01(i, 19);
        let speed = if emitting {
            0.50 + 0.45 * h1
        } else if active {
            0.17 + 0.18 * h1
        } else {
            0.07 + 0.08 * h1
        };
        let p = fract(elapsed * speed + h2);
        let swirl = (elapsed * (0.4 + 0.5 * h3) + h1 * std::f32::consts::TAU).sin() * 0.5;
        let angle = h3 * std::f32::consts::TAU + swirl + p * (h1 - 0.5) * 1.6;
        let spread = if emitting { 0.78 } else if active { 0.52 } else { 0.38 };
        let dist = radius * (0.40 + p * spread);
        let rise = p * p * radius * (if emitting { 0.22 } else { 0.10 });
        let pos = center
            + egui::vec2(angle.cos() * dist, angle.sin() * dist - rise);
        let fade = (1.0 - p).powf(1.8);
        let base = if working {
            96.0
        } else if listening {
            80.0
        } else if active {
            42.0
        } else {
            14.0
        };
        let alpha = (fade * base * (0.5 + 0.5 * h1)).clamp(0.0, 255.0) as u8;
        let smoke = lerp_color(
            Color32::from_rgb(128, 12, 24),
            Color32::from_rgb(232, 74, 48),
            p * 0.8 + h2 * 0.12,
        );
        let size = radius * (0.06 + 0.17 * p) * (0.7 + 0.5 * h1);
        // Outer wispy veil plus denser ember center.
        painter.circle_filled(pos, size * 1.8, with_alpha(smoke, (alpha as f32 * 0.38) as u8));
        painter.circle_filled(pos, size, with_alpha(smoke, alpha));
        // A few dim embers ride the vapor.
        if i % 9 == 0 && p > 0.15 && alpha > 26 {
            painter.circle_filled(
                pos,
                (radius * 0.022).max(1.0),
                with_alpha(lerp_color(state, ACCENT_HOT, 0.5), alpha.min(170)),
            );
        }
    }

    // Power arcs: jagged crimson-white lightning leaping off the sphere while working/listening.
    if emitting {
        let arcs = 4u32;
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
                    Stroke::new(2.4_f32, Color32::from_rgba_unmultiplied(214, 28, 46, 44)),
                );
                painter.line_segment(
                    [prev, next],
                    Stroke::new(0.85_f32, Color32::from_rgba_unmultiplied(255, 188, 168, 175)),
                );
                prev = next;
            }
        }
    }

    // Ember core: a deep crimson ember at idle, hot only while emitting.
    let core_hot = if emitting {
        lerp_color(state, Color32::from_rgb(255, 206, 186), 0.42)
    } else if active {
        lerp_color(state, Color32::from_rgb(255, 160, 140), 0.20)
    } else {
        lerp_color(state, Color32::from_rgb(220, 60, 54), 0.06)
    };
    for (scale, alpha) in [(0.66, 16.0), (0.50, 38.0), (0.36, 72.0), (0.23, 118.0), (0.11, 168.0)] {
        let c = if scale <= 0.36 { core_hot } else { state };
        let a = (alpha * (0.35 + 0.65 * energy) * pulse).clamp(0.0, 255.0) as u8;
        painter.circle_filled(center, radius * scale, with_alpha(c, a));
    }
    // Thin machined rim around the glass body.
    painter.circle_stroke(
        center,
        radius * 0.94,
        Stroke::new(
            1.0_f32,
            with_alpha(state, (70.0 + 90.0 * energy * pulse) as u8),
        ),
    );
    painter.circle_stroke(
        center,
        radius * 0.90,
        Stroke::new(0.6_f32, Color32::from_rgba_unmultiplied(198, 210, 224, 28)),
    );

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
    let bright = Color32::from_rgba_unmultiplied(232, 42, 54, (105.0 + 75.0 * energy) as u8);
    let dim = Color32::from_rgba_unmultiplied(158, 18, 32, (55.0 + 48.0 * energy) as u8);
    for i in 1..8 {
        let lat = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::PI / 8.0;
        for j in 0..16 {
            let lon = j as f32 * std::f32::consts::TAU / 16.0;
            painter.line_segment(
                [
                    project(lat, lon),
                    project(lat, lon + std::f32::consts::TAU / 16.0),
                ],
                Stroke::new(1.05_f32, bright),
            );
            painter.line_segment(
                [
                    project(lat, lon),
                    project(lat + std::f32::consts::PI / 8.0, lon + std::f32::consts::PI / 16.0),
                ],
                Stroke::new(0.7_f32, dim),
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
    let tail = 24;
    let ring_base = if emitting {
        145.0
    } else if active {
        68.0
    } else {
        38.0
    };
    let ring_color = lerp_color(ACCENT, ACCENT_HOT, 0.35 + 0.45 * energy);
    for s in 0..tail {
        let t0 = elapsed * ring_speed - s as f32 * 0.11;
        let t1 = t0 - 0.11;
        let ring = |t: f32| {
            let x = t.cos() * radius * 0.92;
            let y = t.sin() * radius * 0.92 * tilt;
            center + egui::vec2(y * 0.35 + x, y * 0.9 - x * 0.12)
        };
        let alpha = (1.0 - s as f32 / tail as f32).powi(2) * ring_base;
        painter.line_segment(
            [ring(t0), ring(t1)],
            Stroke::new(1.15_f32, with_alpha(ring_color, alpha as u8)),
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
