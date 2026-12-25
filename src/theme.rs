//! The look: a wooden box on a green wall, and a shelf with jars.

use egui::{
    Align2, Color32, Context, CornerRadius, CursorIcon, FontData, FontDefinitions, FontFamily, FontId, Painter, Pos2,
    Rect, Response, Role, Sense, Shape, Stroke, StrokeKind, TextureId, Ui, Vec2, WidgetInfo, pos2, vec2,
};
use std::sync::Arc;

pub const WALL: Color32 = Color32::from_rgb(0x1F, 0x3D, 0x36);
pub const SHADOW: Color32 = Color32::from_rgb(0x15, 0x2B, 0x26);
pub const WOOD: Color32 = Color32::from_rgb(0x6E, 0x46, 0x2B);
pub const WOOD_LIT: Color32 = Color32::from_rgb(0x8C, 0x5E, 0x3B);
pub const WOOD_DARK: Color32 = Color32::from_rgb(0x46, 0x2A, 0x1A);
pub const BRASS: Color32 = Color32::from_rgb(0xDC, 0xAC, 0x48);
pub const BRASS_LIT: Color32 = Color32::from_rgb(0xF4, 0xD2, 0x82);
pub const PAPER: Color32 = Color32::from_rgb(0xF8, 0xEC, 0xD2);
pub const INK: Color32 = Color32::from_rgb(0x2A, 0x1A, 0x0F);
pub const NIGHT: Color32 = Color32::from_rgb(0x0E, 0x12, 0x24);

pub fn body(size: f32) -> FontId {
    FontId::new(size, FontFamily::Proportional)
}

pub fn bold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name("bold".into()))
}

pub fn install(ctx: &Context) {
    let mut fonts = FontDefinitions::empty();
    let mut add = |name: &str, families: &[FontFamily], bytes: &'static [u8]| {
        fonts.font_data.insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
        for family in families {
            fonts.families.entry(family.clone()).or_default().push(name.to_owned());
        }
    };
    let text = [FontFamily::Proportional, FontFamily::Monospace];
    add("Zilla Slab", &text, include_bytes!("../assets/fonts/ZillaSlab-SemiBold.ttf"));
    add("Zilla Slab Bold", &[FontFamily::Name("bold".into())], include_bytes!("../assets/fonts/ZillaSlab-Bold.ttf"));
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);
}

/// Long thin lines, as in planed wood.
fn grain(painter: &Painter, rect: Rect, along_x: bool, seed: u32) {
    let painter = painter.with_clip_rect(rect.intersect(painter.clip_rect()));
    let across = if along_x { rect.height() } else { rect.width() };
    let length = if along_x { rect.width() } else { rect.height() };
    let mut noise = seed.wrapping_mul(2_654_435_761);
    let mut next = |limit: f32| {
        noise = noise.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (noise >> 16) as f32 / 65536.0 * limit
    };
    for _ in 0..(across * length / 2600.0) as usize + 2 {
        let (offset, start, size) = (next(across), next(length) - 40.0, 40.0 + next(180.0));
        let line = |t: f32| if along_x { rect.min + vec2(t, offset) } else { rect.min + vec2(offset, t) };
        painter.line_segment([line(start), line(start + size)], Stroke::new(1.0, WOOD_DARK.gamma_multiply(0.45)));
    }
}

pub fn plank(painter: &Painter, rect: Rect) {
    painter.rect_filled(rect.translate(vec2(0.0, 5.0)), 0.0, SHADOW);
    painter.rect_filled(rect, 0.0, WOOD);
    grain(painter, rect, true, 9);
    painter.hline(rect.x_range(), rect.top() + 1.0, Stroke::new(2.0, WOOD_LIT));
    painter.hline(rect.x_range(), rect.bottom() - 1.0, Stroke::new(2.0, WOOD_DARK));
}

/// A frame around `inside`, with mitred corners.
pub fn frame(painter: &Painter, inside: Rect, thick: f32) {
    let outside = inside.expand(thick);
    painter.rect_filled(outside.translate(vec2(0.0, thick * 0.6)), 2.0, SHADOW);
    painter.rect_filled(outside, 2.0, WOOD);
    let (top, bottom) = (outside.with_max_y(inside.top()), outside.with_min_y(inside.bottom()));
    let (left, right) = (outside.with_max_x(inside.left()), outside.with_min_x(inside.right()));
    grain(painter, left.shrink2(vec2(0.0, thick)), false, 1);
    grain(painter, right.shrink2(vec2(0.0, thick)), false, 2);
    grain(painter, top.shrink2(vec2(thick, 0.0)), true, 3);
    grain(painter, bottom.shrink2(vec2(thick, 0.0)), true, 4);
    let corners = [
        (outside.left_top(), inside.left_top()),
        (outside.right_top(), inside.right_top()),
        (outside.left_bottom(), inside.left_bottom()),
        (outside.right_bottom(), inside.right_bottom()),
    ];
    for (a, b) in corners {
        painter.line_segment([a, b], Stroke::new(1.0, WOOD_DARK));
    }
    painter.rect_stroke(outside, 2.0, Stroke::new(2.0, WOOD_LIT), StrokeKind::Inside);
    painter.rect_stroke(inside, 0.0, Stroke::new(2.0, WOOD_DARK), StrokeKind::Outside);
}

/// A small brass plate, screwed on.
pub fn plaque(painter: &Painter, center: Pos2, text: &str, size: f32) {
    let galley = painter.layout_no_wrap(text.to_owned(), body(size), INK);
    let rect = Rect::from_center_size(center, galley.size() + vec2(size * 2.6, size * 0.6));
    painter.rect_filled(rect.translate(vec2(0.0, 2.0)), 3.0, WOOD_DARK);
    painter.rect_filled(rect, 3.0, BRASS);
    painter.hline(rect.x_range().shrink(3.0), rect.top() + 1.0, Stroke::new(1.5, BRASS_LIT));
    for x in [rect.left() + size * 0.55, rect.right() - size * 0.55] {
        painter.circle_filled(pos2(x, rect.center().y), size * 0.17, WOOD_DARK);
    }
    painter.galley(rect.center() - galley.size() / 2.0, galley, INK);
}

/// A jar with a cork and a paper label. The chosen one stands a little higher.
pub fn jar(ui: &Ui, place: Rect, content: TextureId, name: &str, chosen: bool) -> Response {
    let response = ui.interact(place, ui.scope_id().with(("jar", name)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, name));
    let painter = ui.painter();
    let small = place.width() < 60.0;
    let lift = if chosen {
        place.height() * 0.09
    } else if response.hovered() {
        2.0
    } else {
        0.0
    };
    let place = place.with_min_y(place.top() + place.height() * 0.09).translate(vec2(0.0, -lift));
    let head = place.height() * 0.13;
    let body = place.with_min_y(place.top() + head * 1.25);
    let radius = CornerRadius::same(if small { 6 } else { 9 });

    if lift > 3.0 {
        let floor =
            Rect::from_center_size(pos2(place.center().x, place.bottom() + lift - 1.0), vec2(place.width() * 0.8, 3.0));
        painter.rect_filled(floor, 2.0, SHADOW);
    }
    let cork = Rect::from_center_size(
        pos2(body.center().x, place.top() + head * 0.45),
        vec2(body.width() * 0.46, head * 0.95),
    );
    painter.rect_filled(cork, 2.0, Color32::from_rgb(0xC6, 0x95, 0x5E));
    let neck = Rect::from_center_size(pos2(body.center().x, body.top()), vec2(body.width() * 0.62, head * 0.6));
    painter.rect_filled(neck, 2.0, Color32::from_rgb(0x8F, 0xB0, 0xA8));

    painter.rect_filled(body, radius, NIGHT);
    let inside = body.shrink(3.0);
    painter.image(content, inside, Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0)), Color32::WHITE);
    let glass = Stroke::new(3.0, Color32::from_rgb(0x9C, 0xBC, 0xB4));
    painter.rect_stroke(body, radius, glass, StrokeKind::Inside);
    let shine = Rect::from_min_size(body.min + vec2(7.0, 8.0), vec2(3.0, body.height() * 0.3));
    painter.rect_filled(shine, 1.5, Color32::from_white_alpha(120));

    let label_height = if small { 17.0 } else { 22.0 };
    let label = Rect::from_min_max(
        pos2(body.left() - 1.0, body.bottom() - label_height - body.height() * 0.1),
        pos2(body.right() + 1.0, body.bottom() - body.height() * 0.1),
    );
    painter.rect_filled(label, 1.0, if chosen { BRASS_LIT } else { PAPER });
    let size = if small { 12.5 } else { 15.0 };
    painter.text(label.center(), Align2::CENTER_CENTER, name, bold(size), INK);
    if chosen || response.has_focus() {
        painter.rect_stroke(body.expand(2.0), radius, Stroke::new(2.5, BRASS), StrokeKind::Outside);
    }
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A wooden button. The chosen one is made of brass.
pub fn button(ui: &Ui, rect: Rect, text: &str, chosen: bool) -> Response {
    let response = ui.interact(rect, ui.scope_id().with(("button", text)), Sense::click());
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, chosen, text));
    let pressed = response.is_pointer_button_down_on();
    let painter = ui.painter();
    let (fill, edge, ink) = match (chosen, response.hovered()) {
        (true, _) => (BRASS, BRASS_LIT, INK),
        (false, true) => (WOOD_LIT, BRASS, PAPER),
        (false, false) => (WOOD, WOOD_LIT, PAPER),
    };
    painter.rect_filled(rect.translate(vec2(0.0, 3.0)), 3.0, SHADOW);
    let rect = if pressed { rect.translate(vec2(0.0, 2.0)) } else { rect };
    painter.rect_filled(rect, 3.0, fill);
    painter.hline(rect.x_range().shrink(2.0), rect.top() + 1.0, Stroke::new(1.5, edge));
    if response.has_focus() {
        painter.rect_stroke(rect.expand(2.0), 4.0, Stroke::new(2.0, PAPER), StrokeKind::Outside);
    }
    let mut size = if rect.width() < 74.0 { 13.5 } else { 15.5 };
    let wanted = painter.layout_no_wrap(text.to_owned(), body(size), ink).size().x;
    size *= ((rect.width() - 9.0) / wanted).min(1.0);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, body(size), ink);
    response.on_hover_cursor(CursorIcon::PointingHand)
}

/// A line of text on a dark strip, readable on top of anything.
pub fn caption(painter: &Painter, top_center: Pos2, width: f32, text: &str, size: f32, opacity: f32) {
    let galley = painter.layout(text.to_owned(), body(size), PAPER, width - 24.0);
    let rect = Align2::CENTER_TOP.anchor_size(top_center, galley.size() + vec2(24.0, 12.0));
    painter.add(Shape::rect_filled(rect, 4.0, NIGHT.gamma_multiply(0.82 * opacity)));
    painter.galley_with_override_text_color(rect.min + vec2(12.0, 6.0), galley, PAPER.gamma_multiply(opacity));
}

pub fn cut_top(rect: &mut Rect, height: f32) -> Rect {
    let (top, rest) = rect.split_top_bottom_at_y(rect.top() + height);
    *rect = rest;
    top
}

pub fn cut_bottom(rect: &mut Rect, height: f32) -> Rect {
    let (rest, bottom) = rect.split_top_bottom_at_y(rect.bottom() - height);
    *rect = rest;
    bottom
}

pub fn cut_left(rect: &mut Rect, width: f32) -> Rect {
    let (left, rest) = rect.split_left_right_at_x(rect.left() + width);
    *rect = rest;
    left
}

pub fn cut_right(rect: &mut Rect, width: f32) -> Rect {
    let (rest, right) = rect.split_left_right_at_x(rect.right() - width);
    *rect = rest;
    right
}

/// The n-th of `count` columns with the same width.
pub fn column(rect: Rect, n: usize, count: usize, gap: f32) -> Rect {
    let width = (rect.width() - gap * (count as f32 - 1.0)) / count as f32;
    Rect::from_min_size(rect.min + Vec2::new(n as f32 * (width + gap), 0.0), vec2(width, rect.height()))
}
