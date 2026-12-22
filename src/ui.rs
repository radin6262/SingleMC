use eframe::egui::{
    self, Align, Align2, Color32, FontFamily, FontId, Layout, Margin, RichText, Rounding, Stroke,
    Ui,
};

use crate::accounts;
use crate::app::{
    Action, App, CreateDialog, Dialog, Event, ExploreKind, ExploreSource, InstanceSettingsDialog,
    ModpackDialog, VersionTab, ViewMode,
};
use crate::instances::{Instance, LoaderKind};
use crate::modrinth;

// Pandora Launcher palette (gpui-component "Default Dark" theme).
pub const BG: Color32 = Color32::from_rgb(10, 10, 10);
pub const BG_ELEVATED: Color32 = Color32::from_rgb(23, 23, 23);
pub const ACCENT: Color32 = Color32::from_rgb(38, 38, 38);
pub const BORDER: Color32 = Color32::from_rgb(38, 38, 38);
pub const INPUT_BORDER: Color32 = Color32::from_rgb(47, 47, 47);
pub const TEXT: Color32 = Color32::from_rgb(250, 250, 250);
pub const TEXT_SOFT: Color32 = Color32::from_rgb(212, 212, 212);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(161, 161, 161);
pub const TEXT_DIM: Color32 = Color32::from_rgb(115, 115, 115);
pub const GREEN: Color32 = Color32::from_rgb(74, 222, 128);
pub const GREEN_BG: Color32 = Color32::from_rgb(20, 83, 45);
pub const GREEN_TEXT: Color32 = Color32::from_rgb(240, 253, 244);
pub const RED: Color32 = Color32::from_rgb(248, 113, 113);
pub const RED_BG: Color32 = Color32::from_rgb(127, 29, 29);
pub const RED_TEXT: Color32 = Color32::from_rgb(254, 242, 242);
pub const YELLOW: Color32 = Color32::from_rgb(250, 204, 21);
pub const BLUE: Color32 = Color32::from_rgb(96, 165, 250);
pub const SELECTION: Color32 = Color32::from_rgb(29, 78, 216);

pub const ICON_KEYS: &[&str] = &[
    "default",
    "grass",
    "stone",
    "sand",
    "oak_planks",
    "book",
    "diamond",
    "gold_ingot",
    "iron_ingot",
    "emerald",
    "redstone",
    "coal",
    "apple",
    "tnt",
    "obsidian",
];

// ---------- style ----------

pub fn setup_style(ctx: &egui::Context) {
    // Fonts: same family as Pandora (Inter + Roboto Mono).
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        "Inter".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/Inter-Regular.ttf")).into(),
    );
    fonts.font_data.insert(
        "RobotoMono".to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/fonts/RobotoMono-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(FontFamily::Proportional)
        .or_default()
        .insert(0, "Inter".to_owned());
    fonts
        .families
        .entry(FontFamily::Monospace)
        .or_default()
        .insert(0, "RobotoMono".to_owned());
    ctx.set_fonts(fonts);
    ctx.set_theme(egui::Theme::Dark);

    let mut style = (*ctx.style()).clone();
    let mut v = egui::Visuals::dark();
    v.override_text_color = Some(TEXT);
    v.panel_fill = BG;
    v.window_fill = BG;
    v.window_stroke = Stroke::new(1.0_f32, BORDER);
    v.window_rounding = Rounding::same(8.0);
    v.menu_rounding = Rounding::same(6.0);
    v.window_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 8.0),
        blur: 24.0,
        spread: 0.0,
        color: Color32::from_black_alpha(140),
    };
    v.popup_shadow = egui::Shadow {
        offset: egui::vec2(0.0, 4.0),
        blur: 16.0,
        spread: 0.0,
        color: Color32::from_black_alpha(110),
    };
    v.faint_bg_color = BG_ELEVATED;
    v.extreme_bg_color = BG;
    v.code_bg_color = BG_ELEVATED;
    v.selection.bg_fill = SELECTION;
    v.selection.stroke = Stroke::new(1.0_f32, TEXT);
    v.hyperlink_color = BLUE;

    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG;
    w.noninteractive.weak_bg_fill = BG;
    w.noninteractive.bg_stroke = Stroke::new(1.0_f32, BORDER);
    w.noninteractive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.noninteractive.rounding = Rounding::same(6.0);

    w.inactive.bg_fill = ACCENT;
    w.inactive.weak_bg_fill = ACCENT;
    w.inactive.bg_stroke = Stroke::new(1.0_f32, INPUT_BORDER);
    w.inactive.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.inactive.rounding = Rounding::same(6.0);

    w.hovered.bg_fill = Color32::from_rgb(41, 41, 41);
    w.hovered.weak_bg_fill = Color32::from_rgb(41, 41, 41);
    w.hovered.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(63, 63, 63));
    w.hovered.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.hovered.rounding = Rounding::same(6.0);

    w.active.bg_fill = Color32::from_rgb(33, 33, 33);
    w.active.weak_bg_fill = Color32::from_rgb(33, 33, 33);
    w.active.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(63, 63, 63));
    w.active.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.active.rounding = Rounding::same(6.0);

    w.open.bg_fill = Color32::from_rgb(33, 33, 33);
    w.open.weak_bg_fill = Color32::from_rgb(33, 33, 33);
    w.open.bg_stroke = Stroke::new(1.0_f32, Color32::from_rgb(63, 63, 63));
    w.open.fg_stroke = Stroke::new(1.0_f32, TEXT);
    w.open.rounding = Rounding::same(6.0);

    style.visuals = v;
    style.spacing.item_spacing = egui::vec2(8.0, 6.0);
    style.spacing.button_padding = egui::vec2(12.0, 5.0);
    style.spacing.interact_size = egui::vec2(28.0, 28.0);
    style.spacing.menu_margin = Margin::same(4.0);
    style.spacing.window_margin = Margin::same(14.0);
    style.spacing.scroll.bar_width = 8.0;
    style.spacing.scroll.floating = false;
    style.text_styles.insert(
        egui::TextStyle::Body,
        FontId::new(14.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Button,
        FontId::new(14.0, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Heading,
        FontId::new(17.5, FontFamily::Proportional),
    );
    style.text_styles.insert(
        egui::TextStyle::Monospace,
        FontId::new(13.0, FontFamily::Monospace),
    );
    ctx.set_style_of(egui::Theme::Dark, style.clone());
    ctx.set_style_of(egui::Theme::Light, style.clone());
    ctx.set_style(style);
}

// ---------- buttons ----------

#[derive(Clone, Copy)]
struct Btn {
    bg: Color32,
    hover: Color32,
    active: Color32,
    fg: Color32,
}

const BTN_GREEN: Btn = Btn {
    bg: GREEN_BG,
    hover: Color32::from_rgb(22, 101, 52),
    active: Color32::from_rgb(21, 128, 61),
    fg: GREEN_TEXT,
};
const BTN_RED: Btn = Btn {
    bg: RED_BG,
    hover: Color32::from_rgb(153, 27, 27),
    active: Color32::from_rgb(185, 28, 28),
    fg: RED_TEXT,
};
const BTN_SECONDARY: Btn = Btn {
    bg: ACCENT,
    hover: Color32::from_rgb(41, 41, 41),
    active: Color32::from_rgb(33, 33, 33),
    fg: TEXT,
};
const BTN_GHOST: Btn = Btn {
    bg: BG,
    hover: ACCENT,
    active: Color32::from_rgb(33, 33, 33),
    fg: TEXT_MUTED,
};
const BTN_INFO: Btn = Btn {
    bg: Color32::from_rgb(13, 52, 62),
    hover: Color32::from_rgb(17, 69, 83),
    active: Color32::from_rgb(22, 86, 104),
    fg: Color32::from_rgb(34, 211, 238),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum BtnIcon {
    None,
    Plus,
    Play,
    Stop,
}

fn draw_btn_icon(painter: &egui::Painter, center: egui::Pos2, icon: BtnIcon, color: Color32) {
    let stroke = Stroke::new(1.6_f32, color);
    match icon {
        BtnIcon::None => {}
        BtnIcon::Plus => {
            painter.line_segment(
                [center + egui::vec2(-5.0, 0.0), center + egui::vec2(5.0, 0.0)],
                stroke,
            );
            painter.line_segment(
                [center + egui::vec2(0.0, -5.0), center + egui::vec2(0.0, 5.0)],
                stroke,
            );
        }
        BtnIcon::Play => {
            painter.add(egui::Shape::convex_polygon(
                vec![
                    center + egui::vec2(-4.0, -5.5),
                    center + egui::vec2(-4.0, 5.5),
                    center + egui::vec2(5.5, 0.0),
                ],
                color,
                Stroke::NONE,
            ));
        }
        BtnIcon::Stop => {
            painter.line_segment(
                [center + egui::vec2(-4.0, -4.0), center + egui::vec2(4.0, 4.0)],
                stroke,
            );
            painter.line_segment(
                [center + egui::vec2(-4.0, 4.0), center + egui::vec2(4.0, -4.0)],
                stroke,
            );
        }
    }
}

fn button_icon(
    ui: &mut Ui,
    label: &str,
    pal: Btn,
    enabled: bool,
    icon: BtnIcon,
    font_size: f32,
    pad_x: f32,
    pad_y: f32,
    min_w: f32,
    min_h: f32,
) -> egui::Response {
    let tcol = if enabled { pal.fg } else { TEXT_DIM };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(font_size, FontFamily::Proportional),
        tcol,
    );
    let icon_w = if icon == BtnIcon::None { 0.0 } else { 18.0 };
    let content_w = icon_w + galley.size().x;
    let w = (content_w + pad_x * 2.0).max(min_w);
    let h = (galley.size().y + pad_y * 2.0).max(min_h);
    let sense = if enabled {
        egui::Sense::click()
    } else {
        egui::Sense::hover()
    };
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(w, h), sense);
    let hovered = enabled && resp.hovered();
    let down = enabled && resp.is_pointer_button_down_on();
    let fill = if !enabled {
        BG_ELEVATED
    } else if down {
        pal.active
    } else if hovered {
        pal.hover
    } else {
        pal.bg
    };
    ui.painter().rect_filled(rect, Rounding::same(6.0), fill);
    let start_x = rect.center().x - content_w * 0.5;
    if icon != BtnIcon::None {
        draw_btn_icon(
            ui.painter(),
            egui::pos2(start_x + 5.0, rect.center().y),
            icon,
            tcol,
        );
    }
    ui.painter().galley(
        egui::pos2(
            start_x + icon_w,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        tcol,
    );
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn button(
    ui: &mut Ui,
    label: &str,
    pal: Btn,
    enabled: bool,
    font_size: f32,
    pad_x: f32,
    pad_y: f32,
    min_w: f32,
    min_h: f32,
) -> egui::Response {
    button_icon(
        ui,
        label,
        pal,
        enabled,
        BtnIcon::None,
        font_size,
        pad_x,
        pad_y,
        min_w,
        min_h,
    )
}

fn btn_primary(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_GREEN, true, 14.0, 16.0, 8.0, 0.0, 34.0)
}

fn btn_primary_icon(ui: &mut Ui, icon: BtnIcon, label: &str) -> egui::Response {
    button_icon(ui, label, BTN_GREEN, true, icon, 14.0, 16.0, 8.0, 0.0, 34.0)
}

fn btn_primary_enabled(ui: &mut Ui, enabled: bool, label: &str) -> egui::Response {
    button(ui, label, BTN_GREEN, enabled, 14.0, 16.0, 8.0, 96.0, 34.0)
}

fn btn_primary_enabled_icon(
    ui: &mut Ui,
    enabled: bool,
    icon: BtnIcon,
    label: &str,
) -> egui::Response {
    button_icon(ui, label, BTN_GREEN, enabled, icon, 14.0, 16.0, 8.0, 96.0, 34.0)
}

fn btn_primary_small(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_GREEN, true, 13.0, 10.0, 5.0, 0.0, 26.0)
}

fn btn_danger_enabled_icon(
    ui: &mut Ui,
    enabled: bool,
    icon: BtnIcon,
    label: &str,
) -> egui::Response {
    button_icon(ui, label, BTN_RED, enabled, icon, 14.0, 16.0, 8.0, 80.0, 34.0)
}

fn btn_danger_small(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_RED, true, 13.0, 10.0, 5.0, 0.0, 26.0)
}

fn btn_info(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_INFO, true, 14.0, 14.0, 8.0, 0.0, 34.0)
}

fn btn_secondary(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_SECONDARY, true, 14.0, 14.0, 7.0, 70.0, 32.0)
}

fn btn_secondary_small(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_SECONDARY, true, 13.0, 10.0, 5.0, 0.0, 28.0)
}

fn btn_ghost(ui: &mut Ui, label: &str) -> egui::Response {
    button(ui, label, BTN_GHOST, true, 13.0, 10.0, 5.0, 0.0, 28.0)
}

fn tab_button(ui: &mut Ui, label: &str, selected: bool) -> egui::Response {
    let base = if selected { TEXT } else { TEXT_SOFT };
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::new(14.5, FontFamily::Proportional),
        base,
    );
    let (rect, resp) =
        ui.allocate_exact_size(egui::vec2(galley.size().x + 24.0, 34.0), egui::Sense::click());
    let color = if selected { TEXT } else if resp.hovered() { TEXT } else { base };
    if resp.hovered() && !selected {
        ui.painter().rect_filled(
            egui::Rect::from_min_max(rect.min + egui::vec2(4.0, 4.0), rect.max - egui::vec2(4.0, 4.0)),
            Rounding::same(6.0),
            ACCENT,
        );
    }
    ui.painter().text(
        rect.center() - egui::vec2(0.0, 1.0),
        Align2::CENTER_CENTER,
        label,
        FontId::new(14.5, FontFamily::Proportional),
        color,
    );
    if selected {
        let bar = egui::Rect::from_min_size(
            egui::pos2(rect.min.x + 6.0, rect.max.y - 2.0),
            egui::vec2(rect.width() - 12.0, 2.0),
        );
        ui.painter().rect_filled(bar, Rounding::same(1.0), TEXT);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn list_row(ui: &mut Ui, selected: bool, text: &str, width: f32) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(width, 24.0), egui::Sense::click());
    if selected {
        ui.painter().rect_filled(
            rect,
            Rounding::same(4.0),
            Color32::from_rgba_unmultiplied(30, 64, 175, 51),
        );
        ui.painter()
            .rect_stroke(rect, Rounding::same(4.0), Stroke::new(1.0_f32, SELECTION));
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(4.0), BG_ELEVATED);
    }
    ui.painter().text(
        rect.left_center() + egui::vec2(8.0, 0.0),
        Align2::LEFT_CENTER,
        text,
        FontId::proportional(13.5),
        TEXT,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn progress_bar(ui: &mut Ui, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(180.0, 6.0), egui::Sense::hover());
    ui.painter()
        .rect_filled(rect, Rounding::same(3.0), ACCENT);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * f, rect.height()),
        );
        ui.painter()
            .rect_filled(fill, Rounding::same(3.0), GREEN);
    }
}

fn paint_emblem(painter: &egui::Painter, center: egui::Pos2, r: f32, color: Color32) {
    let stroke = Stroke::new(1.5_f32, color);
    let mut pts = Vec::new();
    for i in 0..6 {
        let a = std::f32::consts::FRAC_PI_6 + i as f32 * std::f32::consts::PI / 3.0;
        pts.push(center + egui::vec2(a.cos() * r, a.sin() * r));
    }
    painter.add(egui::Shape::closed_line(pts.clone(), stroke));
    for idx in [1usize, 3, 5] {
        painter.line_segment([center, pts[idx]], stroke);
    }
}

// ---------- shared drawing helpers ----------

pub fn paint_block(painter: &egui::Painter, rect: egui::Rect, key: &str) {
    let px = rect.width() / 8.0;
    for y in 0..8 {
        for x in 0..8 {
            let r = egui::Rect::from_min_size(
                rect.min + egui::vec2(x as f32 * px, y as f32 * px),
                egui::vec2(px + 0.4, px + 0.4),
            );
            painter.rect_filled(r, Rounding::same(0.0), pixel_color(key, x, y));
        }
    }
    painter.rect_stroke(
        rect,
        Rounding::same(4.0),
        Stroke::new(1.0_f32, Color32::from_rgb(63, 63, 63)),
    );
}

fn pixel_color(key: &str, x: usize, y: usize) -> Color32 {
    let r = (x * 37 + y * 91 + x * y * 7 + key.len() * 13) % 11;
    let pick = |b: (u8, u8, u8), l: (u8, u8, u8), d: (u8, u8, u8)| -> Color32 {
        let c = if r < 3 {
            l
        } else if r < 5 {
            d
        } else {
            b
        };
        Color32::from_rgb(c.0, c.1, c.2)
    };
    match key {
        "default" => {
            if y < 3 {
                pick((88, 165, 62), (104, 185, 74), (72, 142, 50))
            } else {
                pick((134, 96, 67), (150, 110, 78), (116, 82, 56))
            }
        }
        "grass" => pick((88, 165, 62), (104, 185, 74), (72, 142, 50)),
        "stone" | "cobblestone" => pick((128, 128, 128), (142, 142, 142), (112, 112, 112)),
        "diamond" => pick((74, 210, 220), (120, 232, 240), (52, 176, 190)),
        "gold" | "gold_ingot" => pick((245, 200, 50), (255, 224, 96), (212, 164, 30)),
        "iron" | "iron_ingot" => pick((205, 205, 210), (228, 228, 232), (170, 170, 176)),
        "redstone" | "redstone_dust" => pick((200, 40, 40), (235, 70, 60), (160, 25, 25)),
        "emerald" => pick((40, 190, 90), (80, 230, 120), (25, 150, 65)),
        "coal" => pick((45, 45, 48), (70, 70, 74), (25, 25, 28)),
        "apple" => pick((205, 40, 45), (235, 80, 70), (165, 25, 32)),
        "book" => pick((150, 105, 65), (175, 130, 85), (120, 82, 48)),
        "tnt" => {
            if y == 3 || y == 4 {
                pick((238, 238, 230), (250, 250, 245), (214, 214, 205))
            } else if y == 0 {
                pick((150, 40, 35), (170, 55, 48), (125, 30, 26))
            } else {
                pick((205, 45, 40), (232, 70, 62), (172, 32, 30))
            }
        }
        "obsidian" => pick((40, 28, 62), (62, 45, 90), (26, 18, 42)),
        "sand" => pick((219, 205, 150), (235, 222, 170), (196, 180, 126)),
        "oak_planks" | "oak" | "wood" => pick((162, 130, 78), (180, 148, 95), (138, 108, 62)),
        _ => pick((128, 128, 128), (150, 150, 150), (105, 105, 105)),
    }
}

pub fn paint_avatar(painter: &egui::Painter, rect: egui::Rect, name: &str) {
    let h = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let bg = [
        Color32::from_rgb(70, 110, 170),
        Color32::from_rgb(80, 140, 90),
        Color32::from_rgb(150, 90, 60),
        Color32::from_rgb(120, 80, 150),
        Color32::from_rgb(60, 140, 150),
        Color32::from_rgb(170, 120, 50),
    ][(h % 6) as usize];
    painter.rect_filled(rect, Rounding::same(6.0), bg);
    let head = egui::Rect::from_center_size(
        rect.center() + egui::vec2(0.0, rect.height() * 0.07),
        egui::vec2(rect.width() * 0.62, rect.height() * 0.62),
    );
    let skin = Color32::from_rgb(236, 192, 152);
    painter.rect_filled(head, Rounding::same(0.0), skin);
    let hair = [
        Color32::from_rgb(60, 40, 25),
        Color32::from_rgb(35, 30, 30),
        Color32::from_rgb(190, 150, 70),
        Color32::from_rgb(120, 60, 30),
    ][((h >> 3) % 4) as usize];
    painter.rect_filled(
        egui::Rect::from_min_size(head.min, egui::vec2(head.width(), head.height() * 0.34)),
        Rounding::same(0.0),
        hair,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(head.min, egui::vec2(head.width() * 0.14, head.height() * 0.62)),
        Rounding::same(0.0),
        hair,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(head.max.x - head.width() * 0.14, head.min.y),
            egui::vec2(head.width() * 0.14, head.height() * 0.62),
        ),
        Rounding::same(0.0),
        hair,
    );
    let ew = head.width() * 0.16;
    let ey = head.min.y + head.height() * 0.52;
    let eye = Color32::from_rgb(50, 70, 110);
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(head.min.x + head.width() * 0.2, ey),
            egui::vec2(ew, ew),
        ),
        Rounding::same(0.0),
        eye,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(head.min.x + head.width() * 0.64, ey),
            egui::vec2(ew, ew),
        ),
        Rounding::same(0.0),
        eye,
    );
    painter.rect_filled(
        egui::Rect::from_min_size(
            egui::pos2(
                head.min.x + head.width() * 0.36,
                head.min.y + head.height() * 0.76,
            ),
            egui::vec2(head.width() * 0.28, head.height() * 0.07),
        ),
        Rounding::same(0.0),
        Color32::from_rgb(150, 90, 80),
    );
    painter.rect_stroke(rect, Rounding::same(6.0), Stroke::new(1.0_f32, BORDER));
}

fn group_box<R>(ui: &mut Ui, title: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin {
            left: 12.0,
            right: 12.0,
            top: 10.0,
            bottom: 10.0,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.label(RichText::new(title).size(13.0).color(TEXT_MUTED));
            ui.add_space(6.0);
            add(ui)
        })
        .inner
}

fn icon_picker(ui: &mut Ui, current: &mut String) {
    ui.spacing_mut().item_spacing = egui::vec2(5.0, 5.0);
    ui.horizontal_wrapped(|ui| {
        for key in ICON_KEYS {
            let (rect, resp) = ui.allocate_exact_size(egui::vec2(24.0, 24.0), egui::Sense::click());
            if *current == *key {
                ui.painter().rect_stroke(
                    rect.expand(3.0),
                    Rounding::same(4.0),
                    Stroke::new(2.0_f32, GREEN),
                );
            } else if resp.hovered() {
                ui.painter()
                    .rect_filled(rect.expand(3.0), Rounding::same(4.0), ACCENT);
            }
            paint_block(ui.painter(), rect, key);
            if resp.clicked() {
                *current = key.to_string();
            }
        }
    });
}

fn java_label(app: &App, path: &str) -> String {
    if path.is_empty() {
        return "Automatic (newest Java found)".to_string();
    }
    match app.javas.iter().find(|j| j.path == path) {
        Some(j) => format!("Java {}  —  {}", j.version, path),
        None => path.to_string(),
    }
}

// ---------- main draw ----------

pub fn draw(ctx: &egui::Context, app: &mut App) {
    status_bar(ctx, app);
    sidebar(ctx, app);
    if app.explore_open {
        explore_page(ctx, app);
    } else if app.selected.is_some() {
        central(ctx, app);
    } else {
        instances_page(ctx, app);
    }
    dialogs(ctx, app);
    tasks_popup(ctx, app);
}

fn status_bar(ctx: &egui::Context, app: &mut App) {
    egui::TopBottomPanel::bottom("status_bar")
        .frame(
            egui::Frame::none()
                .fill(BG_ELEVATED)
                .inner_margin(Margin::symmetric(12.0, 4.0)),
        )
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                ui.label(RichText::new(app.status.as_str()).size(12.0).color(TEXT_SOFT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let summary = app.java_summary();
                    ui.label(RichText::new(summary).size(12.0).color(TEXT_MUTED));
                });
            });
        });
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum NavIcon {
    None,
    Grid,
    Search,
}

fn sidebar_item(
    ui: &mut Ui,
    label: &str,
    icon_key: Option<&str>,
    active: bool,
    nav: NavIcon,
) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 36.0), egui::Sense::click());
    if active {
        ui.painter().rect_filled(rect, Rounding::same(6.0), ACCENT);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, Rounding::same(6.0), Color32::from_rgb(24, 24, 24));
    }
    let mut x = rect.min.x + 10.0;
    match nav {
        NavIcon::Grid => {
            let c = egui::pos2(x + 7.0, rect.center().y);
            let col = TEXT_MUTED;
            for (dx, dy) in [(-8.0_f32, -8.0_f32), (1.0, -8.0), (-8.0, 1.0), (1.0, 1.0)] {
                ui.painter().rect_filled(
                    egui::Rect::from_min_size(c + egui::vec2(dx, dy), egui::vec2(7.0, 7.0)),
                    Rounding::same(1.5),
                    col,
                );
            }
            x += 26.0;
        }
        NavIcon::Search => {
            let c = egui::pos2(x + 6.0, rect.center().y - 1.0);
            let stroke = Stroke::new(1.6_f32, TEXT_MUTED);
            ui.painter().circle_stroke(c, 5.5, stroke);
            ui.painter()
                .line_segment([c + egui::vec2(4.0, 4.0), c + egui::vec2(9.0, 9.0)], stroke);
            x += 26.0;
        }
        NavIcon::None => {
            if let Some(k) = icon_key {
                let r = egui::Rect::from_min_size(
                    egui::pos2(x, rect.center().y - 11.0),
                    egui::vec2(22.0, 22.0),
                );
                paint_block(ui.painter(), r, k);
                x += 30.0;
            }
        }
    }
    let color = if active {
        TEXT
    } else {
        Color32::from_rgb(229, 229, 229)
    };
    let painter = ui.painter().with_clip_rect(rect.shrink2(egui::vec2(0.0, 1.0)));
    painter.text(
        egui::pos2(x, rect.center().y),
        Align2::LEFT_CENTER,
        label,
        FontId::proportional(14.0),
        color,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn sidebar(ctx: &egui::Context, app: &mut App) {
    egui::SidePanel::left("instances_panel")
        .resizable(false)
        .exact_width(216.0)
        .frame(
            egui::Frame::none()
                .fill(BG)
                .inner_margin(Margin::same(0.0)),
        )
        .show(ctx, |ui| {
            // ---- footer: folders, settings, account ----
            egui::TopBottomPanel::bottom("account_bar")
                .frame(
                    egui::Frame::none()
                        .fill(BG)
                        .inner_margin(Margin {
                            left: 10.0,
                            right: 10.0,
                            top: 6.0,
                            bottom: 10.0,
                        }),
                )
                .show_inside(ui, |ui| {
                    let name = app
                        .accounts
                        .active_account()
                        .map(|a| a.username.clone())
                        .unwrap_or_else(|| "No account".to_string());
                    let (rect, resp) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 38.0),
                        egui::Sense::click(),
                    );
                    if resp.hovered() {
                        ui.painter()
                            .rect_filled(rect, Rounding::same(6.0), ACCENT);
                    }
                    let av = egui::Rect::from_min_size(rect.min + egui::vec2(4.0, 3.0), egui::vec2(32.0, 32.0));
                    paint_avatar(ui.painter(), av, &name);
                    ui.painter().text(
                        rect.min + egui::vec2(44.0, 3.0),
                        Align2::LEFT_TOP,
                        name.as_str(),
                        FontId::proportional(14.0),
                        TEXT,
                    );
                    ui.painter().text(
                        rect.min + egui::vec2(44.0, 21.0),
                        Align2::LEFT_TOP,
                        "Offline account",
                        FontId::proportional(11.5),
                        TEXT_MUTED,
                    );
                    if resp.hovered() {
                        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                    }
                    if resp.clicked() {
                        app.open_accounts_dialog();
                    }
                    ui.add_space(4.0);
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 2.0;
                        if btn_ghost(ui, "Settings")
                            .on_hover_text("Java, memory and JVM defaults")
                            .clicked()
                        {
                            app.open_settings_dialog();
                        }
                        ui.menu_button(
                            RichText::new("Folders").size(13.0).color(TEXT_MUTED),
                            |ui| {
                                if ui.button("Instances folder").clicked() {
                                    crate::app::open_path(&app.dirs.instances);
                                    ui.close_menu();
                                }
                                if ui.button("Data folder").clicked() {
                                    crate::app::open_path(&app.dirs.data);
                                    ui.close_menu();
                                }
                                if ui.button("Logs folder").clicked() {
                                    crate::app::open_path(&app.dirs.logs);
                                    ui.close_menu();
                                }
                                if ui.button("Assets and libraries").clicked() {
                                    crate::app::open_path(&app.dirs.assets);
                                    ui.close_menu();
                                }
                            },
                        );
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(0.0)))
                .show_inside(ui, |ui| {
                    // ---- app header ----
                    let (hrect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 54.0),
                        egui::Sense::hover(),
                    );
                    paint_emblem(ui.painter(), hrect.left_center() + egui::vec2(26.0, 0.0), 11.0, TEXT);
                    ui.painter().text(
                        hrect.left_center() + egui::vec2(46.0, 0.0),
                        Align2::LEFT_CENTER,
                        "SingleMC",
                        FontId::proportional(16.5),
                        TEXT,
                    );

                    egui::Frame::none()
                        .inner_margin(Margin {
                            left: 8.0,
                            right: 8.0,
                            top: 0.0,
                            bottom: 6.0,
                        })
                        .show(ui, |ui| {
                            if sidebar_item(
                                ui,
                                "Instances",
                                None,
                                !app.explore_open && app.selected.is_none(),
                                NavIcon::Grid,
                            )
                            .clicked()
                            {
                                app.go_instances();
                            }
                            if sidebar_item(
                                ui,
                                "Explore",
                                None,
                                app.explore_open,
                                NavIcon::Search,
                            )
                            .on_hover_text("Find and download mods from Modrinth")
                            .clicked()
                            {
                                app.go_explore();
                            }
                            if !app.recent.is_empty() {
                                ui.add_space(12.0);
                                ui.horizontal(|ui| {
                                    ui.add_space(10.0);
                                    ui.label(
                                        RichText::new("Recent Instances").size(12.5).color(TEXT_MUTED),
                                    );
                                });
                                ui.add_space(2.0);
                                let mut go: Option<String> = None;
                                for key in &app.recent {
                                    if let Some(inst) = app.instances.iter().find(|i| &i.key == key) {
                                        let active = !app.explore_open
                                            && app.selected.as_deref() == Some(key.as_str());
                                        if sidebar_item(ui, &inst.name, Some(&inst.icon), active, NavIcon::None)
                                            .clicked()
                                        {
                                            go = Some(key.clone());
                                        }
                                    }
                                }
                                if let Some(k) = go {
                                    app.select_instance(&k);
                                }
                            }
                        });
                });
        });
}

// ---------- shared page helpers ----------

fn short_text(s: &str, max_chars: usize) -> String {
    let count = s.chars().count();
    if count <= max_chars {
        s.to_string()
    } else {
        let mut out: String = s.chars().take(max_chars.saturating_sub(1)).collect();
        out.push('…');
        out
    }
}

fn loader_text(inst: &Instance) -> String {
    if inst.is_fabric() {
        format!("Fabric loader {}", inst.fabric_loader)
    } else if inst.is_quilt() {
        format!("Quilt loader {}", inst.quilt_loader)
    } else if inst.is_neoforge() {
        format!("NeoForge {}", inst.neoforge_version)
    } else {
        "Vanilla".to_string()
    }
}

fn mod_loader_label(inst: &Instance) -> &'static str {
    if inst.is_quilt() {
        "Quilt"
    } else if inst.is_neoforge() {
        "NeoForge"
    } else {
        "Fabric"
    }
}

fn instance_menu(ui: &mut Ui, key: &str, action: &mut Option<Action>) {
    if ui.button("Launch").clicked() {
        *action = Some(Action::Launch(key.to_string()));
        ui.close_menu();
    }
    if ui.button("Kill").clicked() {
        *action = Some(Action::Kill(key.to_string()));
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Instance Settings").clicked() {
        *action = Some(Action::Settings(key.to_string()));
        ui.close_menu();
    }
    if ui.button("Open .minecraft Folder").clicked() {
        *action = Some(Action::OpenFolder(key.to_string()));
        ui.close_menu();
    }
    if ui.button("Copy Instance").clicked() {
        *action = Some(Action::Copy(key.to_string()));
        ui.close_menu();
    }
    ui.separator();
    if ui.button("Delete Instance").clicked() {
        *action = Some(Action::Delete(key.to_string()));
        ui.close_menu();
    }
}

// ---------- instances overview page ----------

fn instances_page(ctx: &egui::Context, app: &mut App) {
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(0.0)))
        .show(ctx, |ui| {
            egui::TopBottomPanel::top("instances_bar")
                .frame(
                    egui::Frame::none().fill(BG_ELEVATED).inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 10.0,
                        bottom: 10.0,
                    }),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Instances").size(18.0).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if btn_primary_icon(ui, BtnIcon::Plus, "Create Instance")
                                .on_hover_text("Create a new Minecraft instance")
                                .clicked()
                            {
                                app.open_create_dialog();
                            }
                            if btn_secondary(ui, "Import Modpack")
                                .on_hover_text("Install a Modrinth modpack (.mrpack)")
                                .clicked()
                            {
                                app.open_modpack_picker();
                            }
                            let current = match app.view_mode {
                                ViewMode::Cards => "View: Cards",
                                ViewMode::List => "View: List",
                            };
                            egui::ComboBox::from_id_salt("instances_view")
                                .width(120.0)
                                .selected_text(RichText::new(current).size(13.5))
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_label(app.view_mode == ViewMode::Cards, "Cards")
                                        .clicked()
                                    {
                                        app.view_mode = ViewMode::Cards;
                                    }
                                    if ui
                                        .selectable_label(app.view_mode == ViewMode::List, "List")
                                        .clicked()
                                    {
                                        app.view_mode = ViewMode::List;
                                    }
                                });
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none().fill(BG).inner_margin(Margin::same(16.0)),
                )
                .show_inside(ui, |ui| {
                    if app.instances.is_empty() {
                        ui.add_space(80.0);
                        ui.vertical_centered(|ui| {
                            ui.label(RichText::new("No instances yet.").size(15.0).color(TEXT_MUTED));
                            ui.add_space(4.0);
                            ui.label(
                                RichText::new("Create an instance to start playing Minecraft.")
                                    .size(13.0)
                                    .color(TEXT_DIM),
                            );
                            ui.add_space(12.0);
                            if btn_primary_icon(ui, BtnIcon::Plus, "Create Instance").clicked() {
                                app.open_create_dialog();
                            }
                        });
                        return;
                    }
                    egui::ScrollArea::vertical()
                        .id_salt("instances_overview")
                        .auto_shrink([false, false])
                        .show(ui, |ui| match app.view_mode {
                            ViewMode::Cards => instances_cards(ui, app),
                            ViewMode::List => instances_list(ui, app),
                        });
                });
        });
}

fn instances_cards(ui: &mut Ui, app: &mut App) {
    let instances = app.instances.clone();
    let mut action: Option<Action> = None;

    let mut names: Vec<String> = vec![String::new()];
    let mut others: Vec<String> = instances
        .iter()
        .filter(|i| !i.group.is_empty())
        .map(|i| i.group.clone())
        .collect();
    others.sort_by(|a, b| a.to_lowercase().cmp(&b.to_lowercase()));
    others.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
    names.extend(others);

    for gname in names {
        let list: Vec<&Instance> = instances.iter().filter(|i| i.group == gname).collect();
        if list.is_empty() {
            continue;
        }
        if !gname.is_empty() {
            ui.label(RichText::new(gname.as_str()).size(13.0).color(TEXT_MUTED));
            ui.add_space(2.0);
        }
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = egui::vec2(12.0, 12.0);
            for inst in list {
                if let Some(a) = instance_card(ui, app, inst) {
                    action = Some(a);
                }
            }
        });
        ui.add_space(14.0);
    }

    if let Some(a) = action {
        app.apply_action(a);
    }
}

fn instance_card(ui: &mut Ui, app: &App, inst: &Instance) -> Option<Action> {
    let mut out: Option<Action> = None;
    let (rect, resp) = ui.allocate_exact_size(egui::vec2(248.0, 92.0), egui::Sense::click());
    let hovered = resp.hovered();
    ui.painter().rect_filled(
        rect,
        Rounding::same(8.0),
        if hovered {
            Color32::from_rgb(31, 31, 31)
        } else {
            Color32::from_rgb(23, 23, 23)
        },
    );
    ui.painter().rect_stroke(
        rect,
        Rounding::same(8.0),
        Stroke::new(
            1.0_f32,
            if hovered {
                Color32::from_rgb(63, 63, 63)
            } else {
                BORDER
            },
        ),
    );
    let irect = egui::Rect::from_min_size(rect.min + egui::vec2(14.0, 18.0), egui::vec2(52.0, 52.0));
    paint_block(ui.painter(), irect, &inst.icon);
    let tx = rect.min.x + 80.0;
    let name = short_text(&inst.name, 20);
    ui.painter().text(
        egui::pos2(tx, rect.min.y + 15.0),
        Align2::LEFT_TOP,
        name,
        FontId::proportional(15.0),
        TEXT,
    );
    let line2 = if inst.mc_version.is_empty() {
        "Version not selected".to_string()
    } else {
        format!("Minecraft {}", inst.mc_version)
    };
    ui.painter().text(
        egui::pos2(tx, rect.min.y + 38.0),
        Align2::LEFT_TOP,
        short_text(&line2, 21),
        FontId::proportional(12.5),
        TEXT_MUTED,
    );
    let line3 = if let Some(st) = app.installs.get(&inst.key) {
        if st.error.is_some() {
            "Install failed".to_string()
        } else {
            st.status.clone()
        }
    } else if app.running.contains_key(&inst.key) {
        "Running".to_string()
    } else {
        loader_text(inst)
    };
    let line3_color = if app.running.contains_key(&inst.key) {
        GREEN
    } else if app.installs.get(&inst.key).map(|s| s.error.is_some()).unwrap_or(false) {
        RED
    } else {
        TEXT_DIM
    };
    ui.painter().text(
        egui::pos2(tx, rect.min.y + 58.0),
        Align2::LEFT_TOP,
        short_text(&line3, 23),
        FontId::proportional(12.0),
        line3_color,
    );
    if let Some(st) = app.installs.get(&inst.key) {
        if st.error.is_none() {
            let bar = egui::Rect::from_min_size(
                egui::pos2(tx, rect.max.y - 12.0),
                egui::vec2(rect.max.x - tx - 14.0, 4.0),
            );
            ui.painter().rect_filled(bar, Rounding::same(2.0), ACCENT);
            let fill = egui::Rect::from_min_size(
                bar.min,
                egui::vec2(bar.width() * st.frac.clamp(0.0, 1.0), bar.height()),
            );
            ui.painter().rect_filled(fill, Rounding::same(2.0), GREEN);
        }
    }
    if app.running.contains_key(&inst.key) {
        ui.painter().circle_filled(
            egui::pos2(rect.max.x - 16.0, rect.min.y + 16.0),
            4.0,
            GREEN,
        );
    }
    if hovered {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    if resp.double_clicked() {
        out = Some(Action::Launch(inst.key.clone()));
    } else if resp.clicked() {
        out = Some(Action::Select(inst.key.clone()));
    }
    resp.context_menu(|ui| instance_menu(ui, &inst.key, &mut out));
    out
}

fn instances_list(ui: &mut Ui, app: &mut App) {
    let instances = app.instances.clone();
    let mut action: Option<Action> = None;
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(4.0))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            for inst in &instances {
                let (rect, resp) =
                    ui.allocate_exact_size(egui::vec2(ui.available_width(), 46.0), egui::Sense::click());
                if resp.hovered() {
                    ui.painter().rect_filled(rect, Rounding::same(6.0), BG_ELEVATED);
                }
                let irect = egui::Rect::from_min_size(
                    rect.min + egui::vec2(10.0, 9.0),
                    egui::vec2(28.0, 28.0),
                );
                paint_block(ui.painter(), irect, &inst.icon);
                ui.painter().text(
                    egui::pos2(rect.min.x + 50.0, rect.min.y + 6.0),
                    Align2::LEFT_TOP,
                    short_text(&inst.name, 38),
                    FontId::proportional(14.0),
                    TEXT,
                );
                let sub = if inst.mc_version.is_empty() {
                    "Version not selected".to_string()
                } else if inst.is_fabric() {
                    format!("Minecraft {}  |  Fabric loader {}", inst.mc_version, inst.fabric_loader)
                } else if inst.is_quilt() {
                    format!("Minecraft {}  |  Quilt loader {}", inst.mc_version, inst.quilt_loader)
                } else if inst.is_neoforge() {
                    format!("Minecraft {}  |  NeoForge {}", inst.mc_version, inst.neoforge_version)
                } else {
                    format!("Minecraft {}", inst.mc_version)
                };
                ui.painter().text(
                    egui::pos2(rect.min.x + 50.0, rect.min.y + 25.0),
                    Align2::LEFT_TOP,
                    sub,
                    FontId::proportional(12.0),
                    TEXT_MUTED,
                );
                if let Some(st) = app.installs.get(&inst.key) {
                    if st.error.is_none() {
                        let bar = egui::Rect::from_min_size(
                            egui::pos2(rect.max.x - 170.0, rect.center().y - 2.0),
                            egui::vec2(150.0, 4.0),
                        );
                        ui.painter().rect_filled(bar, Rounding::same(2.0), ACCENT);
                        let fill = egui::Rect::from_min_size(
                            bar.min,
                            egui::vec2(bar.width() * st.frac.clamp(0.0, 1.0), bar.height()),
                        );
                        ui.painter().rect_filled(fill, Rounding::same(2.0), GREEN);
                    }
                }
                if app.running.contains_key(&inst.key) {
                    ui.painter().circle_filled(
                        egui::pos2(rect.max.x - 20.0, rect.center().y),
                        4.0,
                        GREEN,
                    );
                }
                if resp.hovered() {
                    ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
                }
                if resp.double_clicked() {
                    action = Some(Action::Launch(inst.key.clone()));
                } else if resp.clicked() {
                    action = Some(Action::Select(inst.key.clone()));
                }
                resp.context_menu(|ui| instance_menu(ui, &inst.key, &mut action));
                ui.separator();
            }
        });
    if let Some(a) = action {
        app.apply_action(a);
    }
}

// ---------- instance page ----------

fn central(ctx: &egui::Context, app: &mut App) {
    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(0.0)))
        .show(ctx, |ui| {
            let Some(key) = app.selected.clone() else {
                return;
            };
            let Some(idx) = app.instances.iter().position(|i| i.key == key) else {
                return;
            };
            let inst = app.instances[idx].clone();
            let install_state = app.installs.get(&key).cloned();
            let is_running = app.running.contains_key(&key);
            let pid = app.running.get(&key).copied();

            egui::TopBottomPanel::top("inst_header")
                .frame(
                    egui::Frame::none().fill(BG_ELEVATED).inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 10.0,
                        bottom: 10.0,
                    }),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if ui
                            .add(
                                egui::Button::new(
                                    RichText::new("Instances").size(17.0).color(TEXT_MUTED),
                                )
                                .frame(false),
                            )
                            .on_hover_text("Back to Instances")
                            .clicked()
                        {
                            app.go_instances();
                        }
                        ui.label(RichText::new("›").size(17.0).color(TEXT_DIM));
                        ui.label(RichText::new(inst.name.as_str()).size(17.0).color(TEXT));
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let can = app.can_launch(&inst);
                            if btn_primary_enabled_icon(ui, can, BtnIcon::Play, "Launch")
                                .on_hover_text("Start the game")
                                .clicked()
                            {
                                app.start_launch(key.clone());
                            }
                            if is_running
                                && btn_danger_enabled_icon(ui, true, BtnIcon::Stop, "Kill")
                                    .on_hover_text("Stop the running game")
                                    .clicked()
                            {
                                app.kill_instance(&key);
                            }
                            if btn_info(ui, "Open Folder")
                                .on_hover_text("Open the .minecraft folder")
                                .clicked()
                            {
                                crate::app::open_path(&inst.minecraft_dir());
                            }
                            if btn_info(ui, "Instance Settings").clicked() {
                                app.open_instance_settings(&key);
                            }
                            if btn_danger_small(ui, "Delete").clicked() {
                                app.dialog = Dialog::Delete { key: key.clone() };
                            }
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(
                    egui::Frame::none().fill(BG).inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 4.0,
                        bottom: 12.0,
                    }),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        if tab_button(ui, "Console", app.tab == 0).clicked() {
                            app.tab = 0;
                        }
                        if tab_button(ui, "Worlds", app.tab == 1).clicked() {
                            app.tab = 1;
                            app.load_worlds();
                        }
                        if tab_button(ui, "Mods", app.tab == 2).clicked() {
                            app.tab = 2;
                            app.load_mods();
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if app.tab == 0 {
                                if btn_secondary_small(ui, "Clear").clicked() {
                                    if let Some(dq) = app.logs.get_mut(&key) {
                                        dq.clear();
                                    }
                                }
                            } else if app.tab == 1 {
                                if btn_secondary_small(ui, "Open Worlds Folder").clicked() {
                                    crate::app::open_path(&inst.saves_dir());
                                }
                            } else if btn_secondary_small(ui, "Open Mods Folder").clicked() {
                                crate::app::open_path(&modrinth::mods_dir(&inst));
                            }
                        });
                    });
                    let (drect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(drect, Rounding::same(0.0), BORDER);
                    ui.add_space(8.0);

                    ui.horizontal(|ui| {
                        if let Some(st) = &install_state {
                            if let Some(err) = &st.error {
                                ui.label(RichText::new(format!("Install failed: {err}")).size(13.0).color(RED));
                                if btn_secondary_small(ui, "Dismiss").clicked() {
                                    app.installs.remove(&key);
                                }
                            } else {
                                ui.label(
                                    RichText::new(st.status.as_str()).size(13.0).color(TEXT_MUTED),
                                );
                                progress_bar(ui, st.frac);
                                ui.label(
                                    RichText::new(format!(
                                        "{}%",
                                        (st.frac.clamp(0.0, 1.0) * 100.0).round() as i32
                                    ))
                                    .size(12.0)
                                    .color(TEXT_MUTED),
                                );
                            }
                        } else if let Some(pid) = pid {
                            ui.label(
                                RichText::new(format!("Running  (PID {pid})"))
                                    .size(13.0)
                                    .color(GREEN),
                            );
                        } else if inst.mc_version.is_empty() {
                            ui.label(
                                RichText::new("No version selected. Use Instance Settings to pick one.")
                                    .size(13.0)
                                    .color(YELLOW),
                            );
                        } else if app.accounts.active_account().is_none() {
                            ui.label(
                                RichText::new("Add an offline account to play.")
                                    .size(13.0)
                                    .color(YELLOW),
                            );
                        } else {
                            let acc = app
                                .accounts
                                .active_account()
                                .map(|a| a.username.clone())
                                .unwrap_or_default();
                            ui.label(
                                RichText::new(format!(
                                    "{}  |  Offline player: {acc}",
                                    inst.version_summary()
                                ))
                                .size(13.0)
                                .color(TEXT_MUTED),
                            );
                        }
                    });
                    ui.add_space(6.0);

                    let inner_h = (ui.available_height() - 2.0).max(60.0);
                    if app.tab == 0 {
                        egui::Frame::none()
                            .fill(BG)
                            .stroke(Stroke::new(1.0_f32, BORDER))
                            .rounding(Rounding::same(8.0))
                            .inner_margin(Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.set_min_height(inner_h);
                                ui.set_max_height(inner_h);
                                egui::ScrollArea::vertical()
                                    .id_salt("console_scroll")
                                    .max_height(inner_h)
                                    .auto_shrink([false, false])
                                    .stick_to_bottom(true)
                                    .show(ui, |ui| {
                                        if let Some(dq) = app.logs.get(&key) {
                                            if dq.is_empty() {
                                                ui.label(
                                                    RichText::new("No output yet.")
                                                        .monospace()
                                                        .size(13.0)
                                                        .color(TEXT_DIM),
                                                );
                                            }
                                            for line in dq {
                                                ui.label(
                                                    RichText::new(line.text.as_str())
                                                        .monospace()
                                                        .size(13.0)
                                                        .color(line.color.unwrap_or(TEXT_SOFT)),
                                                );
                                            }
                                        }
                                    });
                            });
                    } else if app.tab == 1 {
                        worlds_tab(ui, app, &inst, inner_h);
                    } else {
                        mods_tab(ui, app, &inst, inner_h);
                    }
                });
        });
}

fn mods_tab(ui: &mut Ui, app: &mut App, inst: &Instance, inner_h: f32) {
    if app.mods_for.as_deref() != Some(inst.key.as_str()) {
        app.load_mods();
    }
    let mut remove: Option<String> = None;
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);
            egui::ScrollArea::vertical()
                .id_salt("mods_scroll")
                .max_height(inner_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.mods.is_empty() {
                        ui.label(
                            RichText::new(
                                "No mods installed in this instance. Use Explore to download mods.",
                            )
                            .size(13.0)
                            .color(TEXT_MUTED),
                        );
                    }
                    for m in &app.mods {
                        ui.horizontal(|ui| {
                            ui.vertical(|ui| {
                                ui.label(RichText::new(m.title.as_str()).size(14.0).color(TEXT));
                                let mut sub = m.filename.clone();
                                if !m.version.is_empty() {
                                    sub.push_str(&format!("  |  {}", m.version));
                                }
                                ui.label(RichText::new(sub).size(11.5).color(TEXT_MUTED));
                            });
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if btn_danger_small(ui, "Remove").clicked() {
                                    remove = Some(m.filename.clone());
                                }
                            });
                        });
                        ui.separator();
                    }
                });
        });
    if let Some(f) = remove {
        app.remove_mod(&inst.key, &f);
    }
}

fn worlds_tab(ui: &mut Ui, app: &mut App, inst: &Instance, inner_h: f32) {
    if app.worlds_for.as_deref() != Some(inst.key.as_str()) {
        app.load_worlds();
    }
    let mut open: Option<std::path::PathBuf> = None;
    let mut del: Option<(String, std::path::PathBuf)> = None;
    egui::Frame::none()
        .fill(BG)
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(8.0))
        .inner_margin(Margin::same(10.0))
        .show(ui, |ui| {
            ui.set_min_height(inner_h);
            ui.set_max_height(inner_h);
            egui::ScrollArea::vertical()
                .id_salt("worlds_scroll")
                .max_height(inner_h)
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if app.worlds.is_empty() {
                        ui.label(
                            RichText::new("No worlds yet. Start the game and create one.")
                                .size(13.0)
                                .color(TEXT_MUTED),
                        );
                    }
                    for w in &app.worlds {
                        ui.horizontal(|ui| {
                            ui.label(RichText::new(w.folder.as_str()).size(14.0).color(TEXT));
                            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                if btn_danger_small(ui, "Delete").clicked() {
                                    del = Some((w.folder.clone(), w.dir.clone()));
                                }
                                if btn_secondary_small(ui, "Open").clicked() {
                                    open = Some(w.dir.clone());
                                }
                            });
                        });
                        ui.separator();
                    }
                });
        });
    if let Some(p) = open {
        crate::app::open_path(&p);
    }
    if let Some((name, dir)) = del {
        app.dialog = Dialog::DeleteWorld {
            key: inst.key.clone(),
            name,
            dir,
        };
    }
}

// ---------- explore page (Modrinth) ----------

enum ExploreAction {
    Mode(ExploreKind),
    Source(ExploreSource),
    Open(crate::modrinth::SearchHit),
    OpenFile {
        project_id: String,
        title: String,
        version: crate::modrinth::ModVersion,
    },
    Target(String),
    Back,
    Search,
}

fn format_count(n: u64) -> String {
    if n >= 1_000_000 {
        format!("{:.1}M", n as f64 / 1_000_000.0)
    } else if n >= 1_000 {
        format!("{:.1}k", n as f64 / 1_000.0)
    } else {
        n.to_string()
    }
}

fn mod_color(id: &str) -> Color32 {
    let palette = [
        Color32::from_rgb(74, 222, 128),
        Color32::from_rgb(96, 165, 250),
        Color32::from_rgb(250, 204, 21),
        Color32::from_rgb(244, 114, 182),
        Color32::from_rgb(167, 139, 250),
        Color32::from_rgb(45, 212, 191),
        Color32::from_rgb(251, 146, 60),
    ];
    let sum: usize = id.bytes().map(|b| b as usize).sum();
    palette[sum % palette.len()]
}

fn mod_icon(ui: &mut Ui, tex: &Option<egui::TextureHandle>, id: &str, size: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(size, size), egui::Sense::hover());
    match tex {
        Some(t) => {
            ui.painter().image(
                t.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
            ui.painter().rect_stroke(
                rect,
                Rounding::same(8.0),
                Stroke::new(1.0_f32, Color32::from_rgb(48, 48, 48)),
            );
        }
        None => {
            ui.painter()
                .rect_filled(rect, Rounding::same(8.0), mod_color(id));
            let letter = id
                .chars()
                .next()
                .or_else(|| id.chars().next())
                .unwrap_or('?')
                .to_uppercase()
                .next()
                .unwrap_or('?');
            ui.painter().text(
                rect.center(),
                Align2::CENTER_CENTER,
                letter.to_string(),
                FontId::proportional(size * 0.45),
                Color32::from_rgb(10, 10, 10),
            );
        }
    }
}

fn explore_page(ctx: &egui::Context, app: &mut App) {
    let mut act: Option<ExploreAction> = None;

    egui::CentralPanel::default()
        .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(0.0)))
        .show(ctx, |ui| {
            let needs_mods = app.explore.mode == ExploreKind::Mod;
            let targets: Vec<(String, String)> = app
                .instances
                .iter()
                .filter(|i| {
                    if needs_mods {
                        i.is_modded()
                    } else {
                        !i.mc_version.is_empty()
                    }
                })
                .map(|i| (i.key.clone(), i.name.clone()))
                .collect();
            let target = app.explore_target_instance().cloned();
            let current_key = target.as_ref().map(|i| i.key.clone());

            egui::TopBottomPanel::top("explore_bar")
                .frame(
                    egui::Frame::none().fill(BG_ELEVATED).inner_margin(Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 10.0,
                        bottom: 10.0,
                    }),
                )
                .show_inside(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(RichText::new("Explore").size(18.0).color(TEXT));
                        ui.add_space(8.0);
                        for kind in [
                            ExploreKind::Mod,
                            ExploreKind::Modpack,
                            ExploreKind::ResourcePack,
                            ExploreKind::ShaderPack,
                        ] {
                            if tab_button(ui, kind.label(), app.explore.mode == kind).clicked() {
                                act = Some(ExploreAction::Mode(kind));
                            }
                        }
                        ui.add_space(4.0);
                        egui::ComboBox::from_id_salt("explore_source")
                            .width(150.0)
                            .selected_text(
                                RichText::new(format!(
                                    "Source: {}",
                                    app.explore.source.label()
                                ))
                                .size(12.5),
                            )
                            .show_ui(ui, |ui| {
                                for src in
                                    [ExploreSource::Modrinth, ExploreSource::CurseForge]
                                {
                                    if ui
                                        .selectable_label(app.explore.source == src, src.label())
                                        .clicked()
                                    {
                                        act = Some(ExploreAction::Source(src));
                                    }
                                }
                            });
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if app.explore.mode != ExploreKind::Modpack && !targets.is_empty() {
                                let current_name = target
                                    .as_ref()
                                    .map(|i| i.name.clone())
                                    .unwrap_or_else(|| "None".to_string());
                                egui::ComboBox::from_id_salt("explore_target")
                                    .width(190.0)
                                    .selected_text(
                                        RichText::new(format!("Install to: {current_name}"))
                                            .size(13.5),
                                    )
                                    .show_ui(ui, |ui| {
                                        for (k, n) in &targets {
                                            if ui
                                                .selectable_label(
                                                    current_key.as_deref() == Some(k.as_str()),
                                                    n,
                                                )
                                                .clicked()
                                            {
                                                act = Some(ExploreAction::Target(k.clone()));
                                            }
                                        }
                                    });
                            }
                        });
                    });
                });

            egui::CentralPanel::default()
                .frame(egui::Frame::none().fill(BG).inner_margin(Margin::same(16.0)))
                .show_inside(ui, |ui| {
                    let kind = app.explore.mode;
                    let source = app.explore.source;
                    let pack_mode = kind == ExploreKind::Modpack;
                    let inst = if pack_mode { None } else { target.clone() };
                    if !pack_mode && inst.is_none() {
                        ui.add_space(80.0);
                        ui.vertical_centered(|ui| {
                            let (title, detail) = if kind == ExploreKind::Mod {
                                (
                                    "No Fabric, Quilt or NeoForge instance yet.",
                                    "Mods need a Fabric, Quilt or NeoForge instance. Create one on the Instances page.",
                                )
                            } else {
                                (
                                    "No instance with a Minecraft version yet.",
                                    "Resource packs and shader packs install into an instance. Create one on the Instances page.",
                                )
                            };
                            ui.label(RichText::new(title).size(15.0).color(TEXT_MUTED));
                            ui.add_space(4.0);
                            ui.label(RichText::new(detail).size(13.0).color(TEXT_DIM));
                            ui.add_space(12.0);
                            if btn_primary_icon(ui, BtnIcon::Plus, "Create Instance").clicked() {
                                app.open_create_dialog();
                            }
                        });
                        return;
                    }

                    ui.horizontal(|ui| {
                        let resp = ui.add(
                            egui::TextEdit::singleline(&mut app.explore.query)
                                .hint_text(format!(
                                    "Search {} for {}...",
                                    source.label(),
                                    kind.plural()
                                ))
                                .desired_width((ui.available_width() - 100.0).max(200.0)),
                        );
                        if resp.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                            act = Some(ExploreAction::Search);
                        }
                        if btn_primary(ui, "Search").clicked() {
                            act = Some(ExploreAction::Search);
                        }
                    });
                    ui.add_space(6.0);
                    if let Some(inst) = &inst {
                        let line = if kind == ExploreKind::Mod {
                            format!(
                                "Showing mods from {} for {}  |  Minecraft {}  |  {}",
                                source.label(),
                                inst.name,
                                if inst.mc_version.is_empty() {
                                    "(any)"
                                } else {
                                    &inst.mc_version
                                },
                                mod_loader_label(inst)
                            )
                        } else {
                            format!(
                                "Showing {} from {} for {}  |  Minecraft {}",
                                kind.plural(),
                                source.label(),
                                inst.name,
                                if inst.mc_version.is_empty() {
                                    "(any)"
                                } else {
                                    &inst.mc_version
                                }
                            )
                        };
                        ui.label(RichText::new(line).size(12.5).color(TEXT_MUTED));
                    } else {
                        ui.label(
                            RichText::new(format!(
                                "Showing {} from {}. Install downloads the pack and creates a new instance.",
                                kind.plural(),
                                source.label()
                            ))
                            .size(12.5)
                            .color(TEXT_MUTED),
                        );
                    }
                    ui.add_space(6.0);
                    let (drect, _) = ui.allocate_exact_size(
                        egui::vec2(ui.available_width(), 1.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().rect_filled(drect, Rounding::same(0.0), BORDER);
                    ui.add_space(8.0);

                    let open = app.explore.open.clone();
                    let open_icon = open
                        .as_ref()
                        .and_then(|p| app.ensure_mod_icon(&p.hit.icon_url));
                    let loading = app.explore.loading;
                    let error = app.explore.error.clone();
                    let searched = app.explore.searched;
                    let results = app.explore.results.clone();
                    let total = app.explore.total;
                    let installing_pid = app.explore.installing.as_ref().map(|(p, _)| p.clone());
                    let icons: Vec<Option<egui::TextureHandle>> = results
                        .iter()
                        .map(|h| app.ensure_mod_icon(&h.icon_url))
                        .collect();
                    let explore = app.explore.clone();

                    egui::ScrollArea::vertical()
                        .id_salt("explore_scroll")
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            if let Some(open) = open {
                                explore_project_ui(ui, &explore, open, open_icon, &mut act);
                                return;
                            }
                            if loading {
                                ui.label(
                                    RichText::new(format!("Searching {}...", source.label()))
                                        .size(13.0)
                                        .color(TEXT_MUTED),
                                );
                            }
                            if let Some(err) = &error {
                                ui.label(
                                    RichText::new(format!("Search failed: {err}"))
                                        .size(13.0)
                                        .color(RED),
                                );
                            }
                            if !loading && error.is_none() {
                                if searched && results.is_empty() {
                                    ui.label(
                                        RichText::new(format!(
                                            "No {} found. Try another search{}.",
                                            kind.plural(),
                                            if pack_mode {
                                                " or check the other source"
                                            } else {
                                                " or check the instance version and loader"
                                            }
                                        ))
                                        .size(13.0)
                                        .color(TEXT_MUTED),
                                    );
                                } else if !results.is_empty() {
                                    ui.label(
                                        RichText::new(format!(
                                            "Top {} of {} {} on {}",
                                            results.len(),
                                            format_count(total),
                                            kind.plural(),
                                            source.label()
                                        ))
                                        .size(12.0)
                                        .color(TEXT_DIM),
                                    );
                                    ui.add_space(4.0);
                                    for (i, hit) in results.iter().enumerate() {
                                        let installing =
                                            installing_pid.as_deref() == Some(hit.project_id.as_str());
                                        mod_card(ui, hit, icons.get(i).cloned().unwrap_or(None), installing, &mut act);
                                        ui.add_space(8.0);
                                    }
                                }
                            }
                        });
                });
        });

    match act {
        Some(ExploreAction::Target(k)) => {
            app.explore.target = Some(k);
            app.explore.results.clear();
            app.explore.total = 0;
            app.explore.searched = false;
            app.explore.loading = false;
            app.explore.open = None;
            app.explore_search();
        }
        Some(ExploreAction::Search) => {
            app.explore.open = None;
            app.explore_search();
        }
        Some(ExploreAction::Open(hit)) => app.explore_open_project(hit),
        Some(ExploreAction::Back) => app.explore_close_project(),
        Some(ExploreAction::OpenFile {
            project_id,
            title,
            version,
        }) => {
            if app.explore.mode == ExploreKind::Modpack {
                app.download_modpack(&project_id, &title, version);
            } else {
                app.open_mod_file_dialog(&project_id, &title, version);
            }
        }
        Some(ExploreAction::Mode(kind)) => {
            app.explore.mode = kind;
            app.explore.results.clear();
            app.explore.total = 0;
            app.explore.searched = false;
            app.explore.loading = false;
            app.explore.error = None;
            app.explore.open = None;
            app.explore_search();
        }
        Some(ExploreAction::Source(src)) => {
            app.explore.source = src;
            app.explore.results.clear();
            app.explore.total = 0;
            app.explore.searched = false;
            app.explore.loading = false;
            app.explore.error = None;
            app.explore.open = None;
            app.explore_search();
        }
        None => {}
    }
}

fn mod_card(
    ui: &mut Ui,
    hit: &modrinth::SearchHit,
    icon: Option<egui::TextureHandle>,
    installing: bool,
    act: &mut Option<ExploreAction>,
) {
    egui::Frame::none()
        .fill(Color32::from_rgb(23, 23, 23))
        .stroke(Stroke::new(1.0_f32, BORDER))
        .rounding(Rounding::same(10.0))
        .inner_margin(Margin {
            left: 12.0,
            right: 12.0,
            top: 12.0,
            bottom: 12.0,
        })
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                mod_icon(ui, &icon, &hit.title, 54.0);
                ui.add_space(6.0);
                let tw = (ui.available_width() - 190.0).max(160.0);
                ui.allocate_ui_with_layout(
                    egui::vec2(tw, 64.0),
                    Layout::top_down(Align::LEFT),
                    |ui| {
                        ui.label(RichText::new(short_text(&hit.title, 48)).size(15.5).color(TEXT));
                        let mut meta = format!(
                            "by {}",
                            if hit.author.is_empty() {
                                "unknown"
                            } else {
                                &hit.author
                            }
                        );
                        meta.push_str(&format!("  |  {} downloads", format_count(hit.downloads)));
                        let cats: Vec<&str> = hit
                            .categories
                            .iter()
                            .filter(|c| {
                                !matches!(c.as_str(), "fabric" | "neoforge" | "forge" | "quilt")
                            })
                            .take(3)
                            .map(|s| s.as_str())
                            .collect();
                        if !cats.is_empty() {
                            meta.push_str(&format!("  |  {}", cats.join(", ")));
                        }
                        ui.label(RichText::new(short_text(&meta, 70)).size(12.0).color(TEXT_MUTED));
                        ui.add_space(3.0);
                        ui.label(
                            RichText::new(short_text(&hit.description, 150))
                                .size(12.5)
                                .color(TEXT_SOFT),
                        );
                    },
                );
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if installing {
                        ui.label(RichText::new("Installing...").size(12.5).color(GREEN));
                    }
                    if btn_secondary(ui, "View").clicked() {
                        *act = Some(ExploreAction::Open(hit.clone()));
                    }
                });
            });
        });
}

fn version_chip(ui: &mut Ui, label: &str) -> egui::Response {
    let galley = ui.painter().layout_no_wrap(
        label.to_string(),
        FontId::proportional(12.5),
        TEXT,
    );
    let (rect, resp) = ui.allocate_exact_size(
        egui::vec2(galley.size().x + 16.0, 24.0),
        egui::Sense::click(),
    );
    let fill = if resp.hovered() {
        ACCENT
    } else {
        Color32::from_rgb(23, 23, 23)
    };
    let border = if resp.hovered() {
        Color32::from_rgb(80, 80, 80)
    } else {
        BORDER
    };
    ui.painter().rect_filled(rect, Rounding::same(5.0), fill);
    ui.painter()
        .rect_stroke(rect, Rounding::same(5.0), Stroke::new(1.0_f32, border));
    ui.painter().galley(
        egui::pos2(
            rect.center().x - galley.size().x * 0.5,
            rect.center().y - galley.size().y * 0.5,
        ),
        galley,
        TEXT,
    );
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    resp
}

fn version_label(v: &crate::modrinth::ModVersion) -> String {
    if v.name.is_empty() {
        v.version_number.clone()
    } else {
        v.name.clone()
    }
}

fn explore_project_ui(
    ui: &mut Ui,
    explore: &crate::app::ExploreState,
    open: crate::app::OpenProject,
    icon: Option<egui::TextureHandle>,
    act: &mut Option<ExploreAction>,
) {
    if btn_secondary_small(ui, "← Back to results").clicked() {
        *act = Some(ExploreAction::Back);
    }
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        mod_icon(ui, &icon, &open.hit.title, 64.0);
        ui.add_space(8.0);
        ui.allocate_ui_with_layout(
            egui::vec2((ui.available_width() - 8.0).max(200.0), 64.0),
            Layout::top_down(Align::LEFT),
            |ui| {
                ui.label(RichText::new(open.hit.title.as_str()).size(20.0).color(TEXT));
                let mut meta = format!(
                    "by {}",
                    if open.hit.author.is_empty() {
                        "unknown".to_string()
                    } else {
                        open.hit.author.clone()
                    }
                );
                meta.push_str(&format!("  |  {} downloads", format_count(open.hit.downloads)));
                meta.push_str(&format!("  |  {} followers", format_count(open.hit.follows)));
                if !open.hit.categories.is_empty() {
                    meta.push_str(&format!("  |  {}", open.hit.categories.join(", ")));
                }
                ui.label(RichText::new(meta).size(12.5).color(TEXT_MUTED));
                if !open.hit.description.is_empty() {
                    ui.label(
                        RichText::new(short_text(&open.hit.description, 190))
                            .size(13.0)
                            .color(TEXT_SOFT),
                    );
                }
            },
        );
    });
    ui.add_space(12.0);

    let installing_version = explore
        .installing
        .as_ref()
        .filter(|(p, _)| p == &open.hit.project_id)
        .map(|(_, v)| v.clone());

    if open.loading {
        ui.label(RichText::new("Loading versions...").size(13.0).color(TEXT_MUTED));
        return;
    }
    if let Some(err) = &open.error {
        ui.label(
            RichText::new(format!("Could not load versions: {err}"))
                .size(13.0)
                .color(RED),
        );
        return;
    }
    if open.versions.is_empty() {
        ui.label(
            RichText::new("No matching versions found for this instance.")
                .size(13.0)
                .color(TEXT_MUTED),
        );
        return;
    }

    let recommended = open.versions.first().cloned();
    if let Some(rec) = &recommended {
        let mc = rec
            .game_versions
            .iter()
            .take(3)
            .cloned()
            .collect::<Vec<String>>()
            .join(", ");
        ui.label(RichText::new("Recommended").size(11.5).color(GREEN));
        egui::Frame::none()
            .fill(Color32::from_rgb(18, 33, 24))
            .stroke(Stroke::new(1.0_f32, Color32::from_rgb(30, 68, 44)))
            .rounding(Rounding::same(10.0))
            .inner_margin(Margin::same(12.0))
            .show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                ui.horizontal(|ui| {
                    ui.allocate_ui_with_layout(
                        egui::vec2((ui.available_width() - 140.0).max(200.0), 40.0),
                        Layout::top_down(Align::LEFT),
                        |ui| {
                            ui.label(
                                RichText::new(short_text(&version_label(rec), 70))
                                    .size(14.5)
                                    .color(TEXT),
                            );
                            let meta_line = match open.loader.as_str() {
                                "modpack" => format!(
                                    "{}  |  Modpack",
                                    if mc.is_empty() { "-".to_string() } else { mc }
                                ),
                                "resourcepack" => format!(
                                    "{}  |  Resource Pack",
                                    if mc.is_empty() { "-".to_string() } else { mc }
                                ),
                                "shader" => format!(
                                    "{}  |  Shader Pack",
                                    if mc.is_empty() { "-".to_string() } else { mc }
                                ),
                                _ => {
                                    let loader_label = match open.loader.as_str() {
                                        "fabric" => "Fabric",
                                        "quilt" => "Quilt",
                                        _ => "NeoForge",
                                    };
                                    format!(
                                        "{}  |  {} {}",
                                        if mc.is_empty() { "-".to_string() } else { mc },
                                        open.mc,
                                        loader_label
                                    )
                                }
                            };
                            ui.label(RichText::new(meta_line).size(12.0).color(TEXT_MUTED));
                        },
                    );
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        if installing_version.as_deref() == Some(rec.id.as_str()) {
                            ui.label(RichText::new("Installing...").size(12.5).color(GREEN));
                        } else if installing_version.is_some() {
                            ui.label(RichText::new("Busy...").size(12.5).color(TEXT_DIM));
                        } else if btn_primary(ui, "Install").clicked() {
                            *act = Some(ExploreAction::OpenFile {
                                project_id: open.hit.project_id.clone(),
                                title: open.hit.title.clone(),
                                version: rec.clone(),
                            });
                        }
                    });
                });
            });
        ui.add_space(14.0);
    }

    // Group all other versions by their main game version.
    let mut groups: Vec<(String, Vec<crate::modrinth::ModVersion>)> = Vec::new();
    for v in open.versions.iter().skip(1) {
        let key = if !open.mc.is_empty() && v.game_versions.iter().any(|g| g == &open.mc) {
            open.mc.clone()
        } else {
            v.game_versions
                .last()
                .cloned()
                .unwrap_or_else(|| "Other".to_string())
        };
        if let Some(g) = groups.iter_mut().find(|g| g.0 == key) {
            g.1.push(v.clone());
        } else {
            groups.push((key, vec![v.clone()]));
        }
    }

    if !groups.is_empty() {
        ui.label(RichText::new("All versions").size(13.0).color(TEXT_MUTED));
        ui.add_space(4.0);
        for (mc_group, list) in &groups {
            ui.add_space(6.0);
            ui.label(RichText::new(mc_group.as_str()).size(14.0).color(TEXT_SOFT));
            ui.add_space(2.0);
            for v in list {
                ui.horizontal(|ui| {
                    ui.label(RichText::new("•").size(13.0).color(TEXT_DIM));
                    let label = short_text(&v.version_number, 40);
                    if installing_version.is_some() {
                        ui.label(RichText::new(label).size(12.5).color(TEXT_DIM));
                    } else if version_chip(ui, &label)
                        .on_hover_text(version_label(v))
                        .clicked()
                    {
                        *act = Some(ExploreAction::OpenFile {
                            project_id: open.hit.project_id.clone(),
                            title: open.hit.title.clone(),
                            version: v.clone(),
                        });
                    }
                    let date = v.date_published.get(0..10).unwrap_or("");
                    ui.label(RichText::new(date).size(11.5).color(TEXT_DIM));
                });
                ui.add_space(2.0);
            }
        }
        ui.add_space(4.0);
        let hint = match open.loader.as_str() {
            "modpack" => "Click a version to download the modpack and install it into a new instance.",
            "resourcepack" => "Click a version to choose the file and install it into the resourcepacks folder.",
            "shader" => "Click a version to choose the file and install it into the shaderpacks folder.",
            _ => "Click a version to choose the file and install it. Missing dependencies are added at their latest version.",
        };
        ui.label(RichText::new(hint).size(12.0).color(TEXT_DIM));
    }
}

fn task_bar(ui: &mut Ui, width: f32, frac: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 6.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, Rounding::same(3.0), ACCENT);
    let f = frac.clamp(0.0, 1.0);
    if f > 0.0 {
        let fill = egui::Rect::from_min_size(
            rect.min,
            egui::vec2(rect.width() * f, rect.height()),
        );
        ui.painter().rect_filled(fill, Rounding::same(3.0), GREEN);
    }
}

fn tasks_popup(ctx: &egui::Context, app: &mut App) {
    let mod_task = app.explore.installing.is_some();
    let installs: Vec<(String, String, f32)> = app
        .instances
        .iter()
        .filter_map(|i| {
            app.installs
                .get(&i.key)
                .filter(|s| s.error.is_none())
                .map(|s| (i.name.clone(), s.status.clone(), s.frac))
        })
        .collect();
    if installs.is_empty() && !mod_task {
        return;
    }
    egui::Window::new("active_tasks")
        .title_bar(false)
        .resizable(false)
        .collapsible(false)
        .anchor(Align2::RIGHT_BOTTOM, [-18.0, -38.0])
        .frame(
            egui::Frame::none()
                .fill(Color32::from_rgb(23, 23, 23))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(52, 52, 52)))
                .rounding(Rounding::same(10.0))
                .inner_margin(Margin::same(14.0)),
        )
        .show(ctx, |ui| {
            ui.set_min_width(330.0);
            ui.horizontal(|ui| {
                ui.label(RichText::new("Active tasks").size(14.0).color(TEXT));
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.label(
                        RichText::new(if mod_task { "Downloading" } else { "Installing" })
                            .size(11.5)
                            .color(GREEN),
                    );
                });
            });
            ui.add_space(2.0);
            for (name, status, frac) in &installs {
                ui.add_space(6.0);
                ui.label(RichText::new(format!("Installing {name}")).size(13.0).color(TEXT));
                ui.label(
                    RichText::new(short_text(status, 60))
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    task_bar(ui, 266.0, *frac);
                    ui.label(
                        RichText::new(format!("{}%", (*frac * 100.0).round() as i32))
                            .size(11.0)
                            .color(TEXT_MUTED),
                    );
                });
            }
            if mod_task {
                ui.add_space(6.0);
                let title = if app.explore.install_title.is_empty() {
                    "mod".to_string()
                } else {
                    app.explore.install_title.clone()
                };
                ui.label(RichText::new(format!("Downloading {title}")).size(13.0).color(TEXT));
                ui.label(
                    RichText::new(short_text(&app.explore.install_status, 60))
                        .size(11.5)
                        .color(TEXT_MUTED),
                );
                ui.add_space(3.0);
                ui.horizontal(|ui| {
                    task_bar(ui, 266.0, app.explore.install_frac);
                    ui.label(
                        RichText::new(format!(
                            "{}%",
                            (app.explore.install_frac * 100.0).round() as i32
                        ))
                        .size(11.0)
                        .color(TEXT_MUTED),
                    );
                });
            }
        });
}

fn mod_file_dialog(ctx: &egui::Context, app: &mut App, d: &mut crate::app::ModFileDialog) {
    let mut submit = false;
    let mut cancel = false;
    let window_title = match d.kind {
        ExploreKind::Mod => "Install mod",
        ExploreKind::ResourcePack => "Install resource pack",
        ExploreKind::ShaderPack => "Install shader pack",
        ExploreKind::Modpack => "Install modpack",
    };
    egui::Window::new(window_title)
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(470.0)
        .show(ctx, |ui| {
            ui.add_space(4.0);
            ui.label(RichText::new(d.title.as_str()).size(16.0).color(TEXT));
            let mut sub = d.version.version_number.clone();
            if let Some(first) = d.version.game_versions.first() {
                sub.push_str(&format!("  |  Minecraft {first}"));
            }
            ui.label(RichText::new(sub).size(12.5).color(TEXT_MUTED));
            ui.add_space(8.0);
            group_box(ui, "File", |ui| {
                if d.version.files.len() > 1 {
                    let current = d
                        .version
                        .files
                        .get(d.file_idx)
                        .map(|f| f.filename.clone())
                        .unwrap_or_default();
                    egui::ComboBox::from_id_salt("mod_file_pick")
                        .width(360.0)
                        .selected_text(RichText::new(current).size(13.0))
                        .show_ui(ui, |ui| {
                            for (i, f) in d.version.files.iter().enumerate() {
                                if ui
                                    .selectable_label(d.file_idx == i, f.filename.as_str())
                                    .clicked()
                                {
                                    d.file_idx = i;
                                    d.filename = f.filename.clone();
                                }
                            }
                        });
                    ui.add_space(4.0);
                } else if let Some(f) = d.version.files.get(d.file_idx) {
                    ui.label(RichText::new(f.filename.as_str()).size(12.5).color(TEXT_MUTED));
                    ui.add_space(4.0);
                }
                ui.horizontal(|ui| {
                    ui.label("Save as:");
                    let out = ui.add(
                        egui::TextEdit::singleline(&mut d.filename)
                            .desired_width(360.0)
                            .hint_text("file name.jar"),
                    );
                    if !d.focused_once {
                        out.request_focus();
                        if let Some(mut state) = egui::TextEdit::load_state(ui.ctx(), out.id) {
                            let n = d.filename.chars().count();
                            state.cursor.set_char_range(Some(egui::text::CCursorRange::two(
                                egui::text::CCursor::new(0),
                                egui::text::CCursor::new(n),
                            )));
                            state.store(ui.ctx(), out.id);
                        }
                        d.focused_once = true;
                    }
                });
            });
            ui.add_space(6.0);
            let target = app
                .explore_target_instance()
                .map(|i| i.name.clone())
                .unwrap_or_else(|| "no instance".to_string());
            let note = match d.kind {
                ExploreKind::Mod => "Missing dependencies are added at their latest version.",
                ExploreKind::ResourcePack => "The zip file goes into the resourcepacks folder.",
                ExploreKind::ShaderPack => "The zip file goes into the shaderpacks folder.",
                ExploreKind::Modpack => "The modpack goes into a new instance.",
            };
            ui.label(
                RichText::new(format!("Install to: {target}   |   {note}"))
                    .size(12.0)
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_primary_enabled(ui, !d.filename.trim().is_empty(), "Install").clicked() {
                    submit = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if submit {
        let dlg = d.clone();
        app.install_mod_file(&dlg);
    } else if cancel {
        app.dialog = Dialog::None;
    }
}

fn modpack_dialog(ctx: &egui::Context, app: &mut App, d: &mut ModpackDialog) {
    let mut submit = false;
    let mut cancel = false;
    egui::Window::new("Install Modpack")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(500.0)
        .show(ctx, |ui| {
            ui.add_space(4.0);
            group_box(ui, "Modpack", |ui| {
                egui::Grid::new("pack_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("File:");
                        let file = d
                            .path
                            .file_name()
                            .map(|s| s.to_string_lossy().to_string())
                            .unwrap_or_default();
                        ui.label(RichText::new(file).size(13.0).color(TEXT_SOFT));
                        ui.end_row();
                        ui.label("Instance name:");
                        ui.add(egui::TextEdit::singleline(&mut d.name).desired_width(320.0));
                        ui.end_row();
                        ui.label("Minecraft:");
                        ui.label(
                            RichText::new(if d.mc_version.is_empty() {
                                "(none)".to_string()
                            } else {
                                d.mc_version.clone()
                            })
                            .size(13.0)
                            .color(TEXT_SOFT),
                        );
                        ui.end_row();
                        ui.label("Mod loader:");
                        let loader = if d.loader == LoaderKind::Vanilla {
                            "Vanilla".to_string()
                        } else {
                            format!("{} {}", d.loader.label(), d.loader_version)
                        };
                        ui.label(RichText::new(loader).size(13.0).color(TEXT_SOFT));
                        ui.end_row();
                        ui.label("Files:");
                        ui.label(RichText::new(d.files.to_string()).size(13.0).color(TEXT_SOFT));
                        ui.end_row();
                    });
            });
            ui.add_space(6.0);
            ui.label(
                RichText::new(
                    "A new instance is created. The loader, pack files and overrides are downloaded into it.",
                )
                .size(12.0)
                .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_primary_enabled(
                    ui,
                    !d.name.trim().is_empty() && !d.mc_version.is_empty(),
                    "Install",
                )
                .clicked()
                {
                    submit = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });
    if submit {
        let dlg = d.clone();
        app.start_modpack_install(&dlg);
    } else if cancel {
        app.dialog = Dialog::None;
    } else if matches!(app.dialog, Dialog::Modpack(_)) {
        app.dialog = Dialog::Modpack(d.clone());
    }
}

// ---------- dialogs ----------

fn dialogs(ctx: &egui::Context, app: &mut App) {
    match app.dialog.clone() {
        Dialog::None => {}
        Dialog::Create(mut d) => create_dialog(ctx, app, &mut d),
        Dialog::ModFile(mut d) => mod_file_dialog(ctx, app, &mut d),
        Dialog::Modpack(mut d) => modpack_dialog(ctx, app, &mut d),
        Dialog::GlobalSettings(mut s) => settings_dialog(ctx, app, &mut s),
        Dialog::Accounts {
            mut input,
            mut editing,
            mut error,
        } => accounts_dialog(ctx, app, &mut input, &mut editing, &mut error),
        Dialog::InstanceSettings(mut dlg) => instance_settings_dialog(ctx, app, &mut dlg),
        Dialog::Delete { key } => delete_dialog(ctx, app, &key),
        Dialog::DeleteWorld { key, name, dir } => delete_world_dialog(ctx, app, &key, &name, &dir),
        Dialog::CrashReport {
            key,
            title,
            dir,
            text,
        } => crash_report_dialog(ctx, app, &key, &title, &dir, &text),
    }
}

fn create_dialog(ctx: &egui::Context, app: &mut App, d: &mut CreateDialog) {
    let mut submit = false;
    let mut cancel = false;
    let mut refresh = false;
    egui::Window::new("Add Instance")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(540.0)
        .show(ctx, |ui| {
            ui.add_space(4.0);
            group_box(ui, "Instance", |ui| {
                egui::Grid::new("create_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Name:");
                        ui.add(
                            egui::TextEdit::singleline(&mut d.name).desired_width(300.0),
                        );
                        ui.end_row();
                        ui.label("Group:");
                        ui.add(
                            egui::TextEdit::singleline(&mut d.group)
                                .desired_width(300.0)
                                .hint_text("Optional"),
                        );
                        ui.end_row();
                        ui.label("Icon:");
                        icon_picker(ui, &mut d.icon);
                        ui.end_row();
                    });
            });
            ui.add_space(8.0);
            group_box(ui, "Version", |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.add(egui::TextEdit::singleline(&mut d.query).desired_width(200.0));
                    if btn_secondary_small(ui, "Refresh").clicked() {
                        refresh = true;
                    }
                    egui::ComboBox::from_id_salt("create_loader")
                        .width(108.0)
                        .selected_text(RichText::new(d.loader.label()).size(13.5))
                        .show_ui(ui, |ui| {
                            for l in [
                                LoaderKind::Vanilla,
                                LoaderKind::Fabric,
                                LoaderKind::Quilt,
                                LoaderKind::NeoForge,
                            ] {
                                if ui.selectable_label(d.loader == l, l.label()).clicked() {
                                    d.loader = l;
                                }
                            }
                        });
                });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    for (t, label) in [
                        (VersionTab::Release, "Releases"),
                        (VersionTab::Snapshot, "Snapshots"),
                        (VersionTab::Old, "Old"),
                        (VersionTab::All, "All"),
                    ] {
                        if tab_button(ui, label, d.version_tab == t).clicked() {
                            d.version_tab = t;
                        }
                    }
                });
                ui.add_space(4.0);
                egui::Frame::none()
                    .fill(BG)
                    .stroke(Stroke::new(1.0_f32, BORDER))
                    .rounding(Rounding::same(6.0))
                    .inner_margin(Margin::same(4.0))
                    .show(ui, |ui| {
                        egui::ScrollArea::vertical()
                            .id_salt("version_list")
                            .max_height(200.0)
                            .auto_shrink([false, false])
                            .show(ui, |ui| {
                                if let Some(m) = &app.manifest {
                                    let q = d.query.trim().to_lowercase();
                                    let mut shown = 0usize;
                                    for v in &m.versions {
                                        if !q.is_empty()
                                            && !v.id.to_lowercase().contains(&q)
                                        {
                                            continue;
                                        }
                                        let kind_ok = match d.version_tab {
                                            VersionTab::All => true,
                                            VersionTab::Release => v.kind == "release",
                                            VersionTab::Snapshot => v.kind == "snapshot",
                                            VersionTab::Old => {
                                                v.kind != "release" && v.kind != "snapshot"
                                            }
                                        };
                                        if !kind_ok {
                                            continue;
                                        }
                                        shown += 1;
                                        if shown > 600 {
                                            break;
                                        }
                                        let sel = d.version == v.id;
                                        let tag = match v.kind.as_str() {
                                            "release" => ("release", GREEN),
                                            "snapshot" => ("snapshot", YELLOW),
                                            _ => ("old", TEXT_DIM),
                                        };
                                        ui.horizontal(|ui| {
                                            let text = format!("{:<14}", v.id);
                                            if list_row(ui, sel, &text, 150.0).clicked() {
                                                d.version = v.id.clone();
                                            }
                                            ui.label(
                                                RichText::new(tag.0)
                                                    .size(11.5)
                                                    .color(tag.1),
                                            );
                                        });
                                    }
                                } else if app.manifest_loading {
                                    ui.label(RichText::new("Loading version list...").color(TEXT_MUTED));
                                } else {
                                    ui.label(
                                        RichText::new("Version list is not available. Check your internet connection and click Refresh.")
                                            .color(TEXT_MUTED),
                                    );
                                }
                            });
                    });
                ui.add_space(4.0);
                let sel = if d.version.is_empty() {
                    "(none)".to_string()
                } else {
                    match d.loader {
                        LoaderKind::Vanilla => format!("{}  (Vanilla)", d.version),
                        LoaderKind::Fabric => format!("{}  with  Fabric loader", d.version),
                        LoaderKind::Quilt => format!("{}  with  Quilt loader", d.version),
                        LoaderKind::NeoForge => format!("{}  with  NeoForge", d.version),
                    }
                };
                ui.label(RichText::new(format!("Selected: {sel}")).size(13.0).color(TEXT_SOFT));
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_primary(ui, "Create").clicked() {
                    submit = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
                if app.manifest_loading {
                    ui.spinner();
                    ui.label(RichText::new("Loading versions...").size(13.0).color(TEXT_MUTED));
                }
            });
        });

    if refresh {
        app.spawn_manifest_fetch();
    }
    if submit {
        app.dialog = Dialog::Create(d.clone());
        app.create_from_dialog(d);
    } else if cancel {
        app.dialog = Dialog::None;
    } else if matches!(app.dialog, Dialog::Create(_)) {
        app.dialog = Dialog::Create(d.clone());
    }
}

fn settings_dialog(ctx: &egui::Context, app: &mut App, s: &mut crate::settings::Settings) {
    let mut submit = false;
    let mut cancel = false;
    let mut redetect = false;
    let mut open_java = false;
    egui::Window::new("Settings")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(600.0)
        .show(ctx, |ui| {
            group_box(ui, "Java", |ui| {
                egui::Grid::new("set_java_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Java runtime:");
                        egui::ComboBox::from_id_salt("global_java_combo")
                            .width(380.0)
                            .selected_text(java_label(app, &s.java_path))
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_label(
                                        s.java_path.is_empty(),
                                        "Automatic (newest Java found)",
                                    )
                                    .clicked()
                                {
                                    s.java_path.clear();
                                }
                                for j in &app.javas {
                                    let p = j.path.clone();
                                    let label = format!("Java {}  —  {}", j.version, p);
                                    if ui
                                        .selectable_label(s.java_path == p, label)
                                        .clicked()
                                    {
                                        s.java_path = p;
                                    }
                                }
                            });
                        ui.end_row();
                        ui.label("Java path:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.java_path)
                                .desired_width(380.0)
                                .hint_text("Leave empty for automatic"),
                        );
                        ui.end_row();
                    });
                ui.add_space(4.0);
                ui.horizontal(|ui| {
                    if btn_secondary_small(ui, "Detect Java Again").clicked() {
                        redetect = true;
                    }
                    if btn_secondary_small(ui, "Open Data Folder").clicked() {
                        open_java = true;
                    }
                });
                if !app.javas_loaded {
                    ui.label(RichText::new("Looking for Java installations...").size(13.0).color(TEXT_MUTED));
                } else if app.javas.is_empty() {
                    ui.label(
                        RichText::new("No Java found. Install Java 17 or 21, or type the path to java.exe.")
                            .size(13.0)
                            .color(YELLOW),
                    );
                }
            });
            ui.add_space(8.0);
            group_box(ui, "Memory and JVM defaults", |ui| {
                egui::Grid::new("set_mem_grid")
                    .num_columns(2)
                    .spacing([10.0, 8.0])
                    .show(ui, |ui| {
                        ui.label("Minimum memory (MB):");
                        ui.add(
                            egui::DragValue::new(&mut s.min_mem_mb).range(128..=65536),
                        );
                        ui.end_row();
                        ui.label("Maximum memory (MB):");
                        ui.add(
                            egui::DragValue::new(&mut s.max_mem_mb).range(128..=65536),
                        );
                        ui.end_row();
                        ui.label("JVM arguments:");
                        ui.add(
                            egui::TextEdit::singleline(&mut s.jvm_args)
                                .desired_width(380.0),
                        );
                        ui.end_row();
                    });
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_primary(ui, "OK").clicked() {
                    submit = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if redetect {
        app.javas_loaded = false;
        let tx = app.tx.clone();
        std::thread::spawn(move || {
            let list = crate::java::detect();
            let _ = tx.send(Event::Javas(list));
        });
    }
    if open_java {
        crate::app::open_path(&app.dirs.java);
    }
    if submit {
        if s.min_mem_mb > s.max_mem_mb {
            s.max_mem_mb = s.min_mem_mb;
        }
        app.settings = s.clone();
        app.settings.save(&app.dirs.data);
        app.dialog = Dialog::None;
    } else if cancel {
        app.dialog = Dialog::None;
    } else if matches!(app.dialog, Dialog::GlobalSettings(_)) {
        app.dialog = Dialog::GlobalSettings(s.clone());
    }
}

fn accounts_dialog(
    ctx: &egui::Context,
    app: &mut App,
    input: &mut String,
    editing: &mut Option<String>,
    error: &mut Option<String>,
) {
    let mut accs = app.accounts.clone();
    let mut close = false;
    egui::Window::new("Offline Accounts")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(520.0)
        .show(ctx, |ui| {
            group_box(ui, "Accounts", |ui| {
                let mut set_active: Option<String> = None;
                let mut start_edit: Option<String> = None;
                let mut remove_id: Option<String> = None;
                egui::ScrollArea::vertical()
                    .id_salt("acc_scroll")
                    .max_height(220.0)
                    .auto_shrink([false, false])
                    .show(ui, |ui| {
                        if accs.list.is_empty() {
                            ui.label(
                                RichText::new("No accounts. Add an offline account below.")
                                    .size(13.0)
                                    .color(TEXT_MUTED),
                            );
                        }
                        for acc in &accs.list {
                            let is_active = accs.active.as_deref() == Some(acc.id.as_str());
                            ui.horizontal(|ui| {
                                let (rect, _) = ui
                                    .allocate_exact_size(egui::vec2(30.0, 30.0), egui::Sense::hover());
                                paint_avatar(ui.painter(), rect, acc.username.as_str());
                                ui.vertical(|ui| {
                                    ui.label(RichText::new(acc.username.as_str()).color(TEXT));
                                    ui.label(
                                        RichText::new(if is_active {
                                            "Offline  |  active account"
                                        } else {
                                            "Offline"
                                        })
                                        .size(11.5)
                                        .color(TEXT_MUTED),
                                    );
                                });
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if btn_danger_small(ui, "Remove").clicked() {
                                        remove_id = Some(acc.id.clone());
                                    }
                                    if btn_secondary_small(ui, "Edit").clicked() {
                                        start_edit = Some(acc.username.clone());
                                    }
                                    if !is_active && btn_primary_small(ui, "Set Active").clicked() {
                                        set_active = Some(acc.id.clone());
                                    }
                                });
                            });
                            ui.separator();
                        }
                    });
                if let Some(id) = set_active {
                    accs.active = Some(id);
                }
                if let Some(id) = remove_id {
                    accs.remove(&id);
                }
                if let Some(name) = start_edit {
                    *input = name.clone();
                    *editing = Some(name);
                    *error = None;
                }
            });
            ui.add_space(8.0);
            let title = if editing.is_some() {
                "Edit account"
            } else {
                "Add offline account"
            };
            group_box(ui, title, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Player name:");
                    ui.add(
                        egui::TextEdit::singleline(input)
                            .desired_width(220.0)
                            .char_limit(16),
                    );
                    if let Some(edit_name) = editing.clone() {
                        if btn_primary_small(ui, "Save").clicked() {
                            let name = input.trim().to_string();
                            match accounts::valid_username(&name) {
                                Err(e) => *error = Some(e),
                                Ok(()) => {
                                    let clash = accs.list.iter().any(|a| {
                                        a.username.eq_ignore_ascii_case(&name)
                                            && a.username != edit_name
                                    });
                                    if clash {
                                        *error = Some(
                                            "An account with this name already exists."
                                                .to_string(),
                                        );
                                    } else {
                                        if let Some(acc) = accs
                                            .list
                                            .iter_mut()
                                            .find(|a| a.username == edit_name)
                                        {
                                            acc.username = name;
                                        }
                                        *editing = None;
                                        input.clear();
                                        *error = None;
                                    }
                                }
                            }
                        }
                        if btn_secondary_small(ui, "Cancel").clicked() {
                            *editing = None;
                            input.clear();
                            *error = None;
                        }
                    } else if btn_primary_small(ui, "Add").clicked() {
                        let name = input.trim().to_string();
                        match accounts::valid_username(&name) {
                            Err(e) => *error = Some(e),
                            Ok(()) => {
                                if accs.list.iter().any(|a| {
                                    a.username.eq_ignore_ascii_case(&name)
                                }) {
                                    *error = Some(
                                        "An account with this name already exists."
                                            .to_string(),
                                    );
                                } else {
                                    accs.add_offline(&name);
                                    input.clear();
                                    *error = None;
                                }
                            }
                        }
                    }
                });
                if let Some(err) = error.as_deref() {
                    ui.add_space(2.0);
                    ui.label(RichText::new(err).size(13.0).color(RED));
                }
                ui.add_space(4.0);
                ui.label(
                    RichText::new(
                        "Offline accounts play without a Microsoft login. The UUID is made from the player name.",
                    )
                    .size(12.0)
                    .color(TEXT_MUTED),
                );
            });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_secondary(ui, "Close").clicked() {
                    close = true;
                }
            });
        });

    app.accounts = accs;
    app.accounts.save(&app.dirs.data);
    if close {
        app.dialog = Dialog::None;
    } else if matches!(app.dialog, Dialog::Accounts { .. }) {
        app.dialog = Dialog::Accounts {
            input: input.clone(),
            editing: editing.clone(),
            error: error.clone(),
        };
    }
}

fn instance_settings_dialog(ctx: &egui::Context, app: &mut App, dlg: &mut InstanceSettingsDialog) {
    let mut submit = false;
    let mut cancel = false;
    let has_manifest = app.manifest.is_some();
    egui::Window::new("Instance Settings")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(640.0)
        .show(ctx, |ui| {
            ui.horizontal(|ui| {
                for (i, label) in ["General", "Java", "Game", "Version"].iter().enumerate() {
                    if tab_button(ui, label, dlg.tab == i).clicked() {
                        dlg.tab = i;
                    }
                }
            });
            ui.add_space(4.0);
            ui.separator();
            ui.add_space(6.0);
            match dlg.tab {
                0 => {
                    group_box(ui, "General", |ui| {
                        egui::Grid::new("is_general")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Name:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut dlg.edit.name)
                                        .desired_width(320.0),
                                );
                                ui.end_row();
                                ui.label("Group:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut dlg.edit.group)
                                        .desired_width(320.0)
                                        .hint_text("Optional"),
                                );
                                ui.end_row();
                                ui.label("Icon:");
                                icon_picker(ui, &mut dlg.edit.icon);
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new(format!(
                                "Folder: {}",
                                dlg.edit.dir.to_string_lossy()
                            ))
                            .size(12.0)
                            .color(TEXT_MUTED),
                        );
                    });
                }
                1 => {
                    group_box(ui, "Java", |ui| {
                        egui::Grid::new("is_java")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Java runtime:");
                                egui::ComboBox::from_id_salt("inst_java_combo")
                                    .width(400.0)
                                    .selected_text(java_label(app, &dlg.edit.java_path))
                                    .show_ui(ui, |ui| {
                                        if ui
                                            .selectable_label(
                                                dlg.edit.java_path.is_empty(),
                                                "Use global Java",
                                            )
                                            .clicked()
                                        {
                                            dlg.edit.java_path.clear();
                                        }
                                        for j in &app.javas {
                                            let p = j.path.clone();
                                            let label =
                                                format!("Java {}  —  {}", j.version, p);
                                            if ui
                                                .selectable_label(
                                                    dlg.edit.java_path == p,
                                                    label,
                                                )
                                                .clicked()
                                            {
                                                dlg.edit.java_path = p;
                                            }
                                        }
                                    });
                                ui.end_row();
                                ui.label("Java path:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut dlg.edit.java_path)
                                        .desired_width(400.0)
                                        .hint_text("Leave empty to use the global Java"),
                                );
                                ui.end_row();
                                ui.label("Minimum memory (MB):");
                                ui.add(
                                    egui::DragValue::new(&mut dlg.edit.min_mem)
                                        .range(0..=65536),
                                );
                                ui.end_row();
                                ui.label("Maximum memory (MB):");
                                ui.add(
                                    egui::DragValue::new(&mut dlg.edit.max_mem)
                                        .range(0..=65536),
                                );
                                ui.end_row();
                                ui.label("JVM arguments:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut dlg.edit.jvm_args)
                                        .desired_width(400.0)
                                        .hint_text("0 memory = use global value"),
                                );
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("Memory values of 0 use the global setting. Empty JVM arguments use the global setting.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                }
                2 => {
                    group_box(ui, "Game", |ui| {
                        egui::Grid::new("is_game")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Game arguments:");
                                ui.add(
                                    egui::TextEdit::singleline(&mut dlg.edit.game_args)
                                        .desired_width(400.0),
                                );
                                ui.end_row();
                                ui.label("Window width:");
                                ui.add(
                                    egui::DragValue::new(&mut dlg.edit.win_width)
                                        .range(0..=10000),
                                );
                                ui.end_row();
                                ui.label("Window height:");
                                ui.add(
                                    egui::DragValue::new(&mut dlg.edit.win_height)
                                        .range(0..=10000),
                                );
                                ui.end_row();
                            });
                        ui.add_space(4.0);
                        ui.label(
                            RichText::new("A window size of 0 uses the default size. Extra arguments are added after the game arguments.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                }
                _ => {
                    group_box(ui, "Version", |ui| {
                        ui.label(
                            RichText::new(format!(
                                "Current: {}",
                                dlg.edit.version_summary()
                            ))
                            .color(TEXT),
                        );
                        ui.add_space(6.0);
                        egui::Grid::new("is_version")
                            .num_columns(2)
                            .spacing([10.0, 8.0])
                            .show(ui, |ui| {
                                ui.label("Minecraft version:");
                                egui::ComboBox::from_id_salt("inst_mc_combo")
                                    .width(300.0)
                                    .height(320.0)
                                    .selected_text(if dlg.mc_version.is_empty() {
                                        "(none)".to_string()
                                    } else {
                                        dlg.mc_version.clone()
                                    })
                                    .show_ui(ui, |ui| {
                                        if let Some(m) = &app.manifest {
                                            let mut n = 0usize;
                                            for v in &m.versions {
                                                n += 1;
                                                if n > 600 {
                                                    break;
                                                }
                                                if ui
                                                    .selectable_label(
                                                        dlg.mc_version == v.id,
                                                        format!("{}  ({})", v.id, v.kind),
                                                    )
                                                    .clicked()
                                                {
                                                    dlg.mc_version = v.id.clone();
                                                }
                                            }
                                        } else {
                                            ui.label("Version list is loading...");
                                        }
                                    });
                                ui.end_row();
                                ui.label("Mod loader:");
                                egui::ComboBox::from_id_salt("inst_loader")
                                    .width(220.0)
                                    .selected_text(RichText::new(dlg.loader.label()).size(13.5))
                                    .show_ui(ui, |ui| {
                                        for l in [
                                            LoaderKind::Vanilla,
                                            LoaderKind::Fabric,
                                            LoaderKind::Quilt,
                                            LoaderKind::NeoForge,
                                        ] {
                                            if ui.selectable_label(dlg.loader == l, l.label()).clicked() {
                                                dlg.loader = l;
                                            }
                                        }
                                    });
                                ui.end_row();
                            });
                        ui.add_space(6.0);
                        let target = match dlg.loader {
                            LoaderKind::Vanilla => format!("{}  (Vanilla)", dlg.mc_version),
                            LoaderKind::Fabric => {
                                format!("{}  with  Fabric loader", dlg.mc_version)
                            }
                            LoaderKind::Quilt => {
                                format!("{}  with  Quilt loader", dlg.mc_version)
                            }
                            LoaderKind::NeoForge => {
                                format!("{}  with  NeoForge (newest version)", dlg.mc_version)
                            }
                        };
                        ui.label(
                            RichText::new(format!("Target: {target}"))
                                .size(13.0)
                                .color(TEXT_MUTED),
                        );
                        ui.add_space(6.0);
                        ui.horizontal(|ui| {
                            if btn_primary_enabled(ui, !dlg.mc_version.is_empty(), "Install / Repair Version")
                                .clicked()
                            {
                                dlg.apply_version = true;
                            }
                            if !has_manifest {
                                ui.label(
                                    RichText::new("Version list loading...")
                                        .size(12.0)
                                        .color(TEXT_DIM),
                                );
                            }
                        });
                        ui.add_space(2.0);
                        ui.label(
                            RichText::new("This downloads the version files again. Changed files are replaced; valid files are kept.")
                                .size(12.0)
                                .color(TEXT_MUTED),
                        );
                    });
                }
            }
            ui.add_space(10.0);
            ui.horizontal(|ui| {
                if btn_primary(ui, "OK").clicked() {
                    submit = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    cancel = true;
                }
            });
        });

    if submit {
        match app.apply_instance_settings(&dlg.edit) {
            Ok(final_key) => {
                if dlg.apply_version {
                    let mc = dlg.mc_version.clone();
                    let loader = dlg.loader;
                    app.dialog = Dialog::None;
                    app.status = format!("Installing {mc}...");
                    app.start_install(final_key, mc, loader, None);
                } else {
                    app.dialog = Dialog::None;
                    app.status = "Instance settings saved.".to_string();
                }
            }
            Err(e) => {
                app.status = format!("Save failed: {e}");
                app.dialog = Dialog::InstanceSettings(dlg.clone());
            }
        }
    } else if cancel {
        app.dialog = Dialog::None;
    } else if matches!(app.dialog, Dialog::InstanceSettings(_)) {
        app.dialog = Dialog::InstanceSettings(dlg.clone());
    }
}

fn delete_dialog(ctx: &egui::Context, app: &mut App, key: &str) {
    let name = app
        .instances
        .iter()
        .find(|i| i.key == key)
        .map(|i| i.name.clone())
        .unwrap_or_else(|| key.to_string());
    let mut close = false;
    egui::Window::new("Delete Instance")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(RichText::new(format!("Delete instance \"{name}\"?")).strong());
            ui.label(
                RichText::new("This removes the instance folder, including its worlds and settings.")
                    .color(TEXT_MUTED),
            );
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if button(ui, "Delete", BTN_RED, true, 14.0, 16.0, 8.0, 70.0, 34.0).clicked() {
                    app.delete_instance(key);
                    close = true;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    close = true;
                }
            });
        });
    if close && matches!(app.dialog, Dialog::Delete { .. }) {
        app.dialog = Dialog::None;
    }
}

fn crash_report_dialog(
    ctx: &egui::Context,
    app: &mut App,
    _key: &str,
    title: &str,
    dir: &std::path::Path,
    text: &str,
) {
    let mut close = false;
    let mut open = false;
    egui::Window::new("Minecraft Crashed")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .default_width(780.0)
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Crash report: {title}"))
                    .size(15.0)
                    .color(TEXT),
            );
            ui.add_space(4.0);
            egui::Frame::none()
                .fill(BG)
                .stroke(Stroke::new(1.0_f32, BORDER))
                .rounding(Rounding::same(6.0))
                .inner_margin(Margin::same(8.0))
                .show(ui, |ui| {
                    egui::ScrollArea::vertical()
                        .id_salt("crash_scroll")
                        .max_height(400.0)
                        .auto_shrink([false, false])
                        .show(ui, |ui| {
                            for line in text.lines() {
                                ui.add(
                                    egui::Label::new(
                                        RichText::new(line).monospace().size(12.5).color(TEXT_SOFT),
                                    )
                                    .selectable(true),
                                );
                            }
                        });
                });
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if btn_primary(ui, "Open Crash Reports Folder").clicked() {
                    open = true;
                }
                if btn_secondary(ui, "Close").clicked() {
                    close = true;
                }
            });
        });
    if open {
        crate::app::open_path(dir);
    }
    if close && matches!(app.dialog, Dialog::CrashReport { .. }) {
        app.dialog = Dialog::None;
    }
}

fn delete_world_dialog(
    ctx: &egui::Context,
    app: &mut App,
    _key: &str,
    name: &str,
    dir: &std::path::Path,
) {
    let mut action = 0u8;
    egui::Window::new("Delete World")
        .collapsible(false)
        .resizable(false)
        .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
        .show(ctx, |ui| {
            ui.label(
                RichText::new(format!("Delete world \"{name}\"?")).strong(),
            );
            ui.label(RichText::new("This cannot be undone.").color(TEXT_MUTED));
            ui.add_space(8.0);
            ui.horizontal(|ui| {
                if button(ui, "Delete", BTN_RED, true, 14.0, 16.0, 8.0, 70.0, 34.0).clicked() {
                    action = 1;
                }
                if btn_secondary(ui, "Cancel").clicked() {
                    action = 2;
                }
            });
        });
    if action == 1 {
        match std::fs::remove_dir_all(dir) {
            Ok(()) => {
                app.worlds.retain(|w| w.dir != dir);
                app.status = "World deleted.".to_string();
            }
            Err(e) => {
                app.status = format!("Delete failed: {e}");
            }
        }
        app.dialog = Dialog::None;
    } else if action == 2 {
        app.dialog = Dialog::None;
    }
}
