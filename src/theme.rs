use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Margin, Pos2, Rect,
    Response, Sense, Shadow, Stroke, TextStyle, Ui, Vec2,
};

use crate::config::ThemeMode;

#[derive(Clone, Copy)]
pub struct MacPalette {
    pub canvas_bg: Color32,
    pub sidebar_bg: Color32,
    pub toolbar_bg: Color32,
    pub elevated_bg: Color32,
    pub control_bg: Color32,
    pub control_hover: Color32,
    pub row_hover: Color32,
    pub row_selected: Color32,
    pub hairline: Color32,
    pub track_bg: Color32,

    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub text_muted: Color32,

    pub accent: Color32,
    pub green: Color32,
    pub amber: Color32,
    pub red: Color32,

    pub pill_blue: Color32,
    pub pill_green: Color32,
    pub pill_amber: Color32,
    pub pill_gray: Color32,
    pub pill_red: Color32,
}

pub fn palette(mode: ThemeMode) -> MacPalette {
    match mode {
        ThemeMode::Dark => MacPalette {
            canvas_bg: Color32::from_rgb(28, 28, 30),
            sidebar_bg: Color32::from_rgb(36, 36, 38),
            toolbar_bg: Color32::from_rgb(35, 35, 37),
            elevated_bg: Color32::from_rgb(44, 44, 46),
            control_bg: Color32::from_rgb(50, 50, 54),
            control_hover: Color32::from_rgb(60, 60, 66),
            row_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            row_selected: Color32::from_rgba_unmultiplied(10, 132, 255, 34),
            hairline: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
            track_bg: Color32::from_rgb(58, 58, 60),

            text_primary: Color32::from_rgb(245, 245, 247),
            text_secondary: Color32::from_rgb(152, 152, 157),
            text_muted: Color32::from_rgb(99, 99, 102),

            accent: Color32::from_rgb(10, 132, 255),
            green: Color32::from_rgb(48, 209, 88),
            amber: Color32::from_rgb(255, 214, 10),
            red: Color32::from_rgb(255, 69, 58),

            pill_blue: Color32::from_rgba_unmultiplied(10, 132, 255, 36),
            pill_green: Color32::from_rgba_unmultiplied(48, 209, 88, 36),
            pill_amber: Color32::from_rgba_unmultiplied(255, 214, 10, 34),
            pill_gray: Color32::from_rgba_unmultiplied(152, 152, 157, 32),
            pill_red: Color32::from_rgba_unmultiplied(255, 69, 58, 36),
        },
        ThemeMode::Light => MacPalette {
            canvas_bg: Color32::from_rgb(255, 255, 255),
            sidebar_bg: Color32::from_rgb(245, 245, 247),
            toolbar_bg: Color32::from_rgb(248, 248, 250),
            elevated_bg: Color32::from_rgb(255, 255, 255),
            control_bg: Color32::from_rgb(236, 236, 240),
            control_hover: Color32::from_rgb(226, 226, 232),
            row_hover: Color32::from_rgb(245, 245, 247),
            row_selected: Color32::from_rgba_unmultiplied(0, 122, 255, 24),
            hairline: Color32::from_rgb(229, 229, 234),
            track_bg: Color32::from_rgb(229, 229, 234),

            text_primary: Color32::from_rgb(29, 29, 31),
            text_secondary: Color32::from_rgb(110, 110, 115),
            text_muted: Color32::from_rgb(174, 174, 178),

            accent: Color32::from_rgb(0, 122, 255),
            green: Color32::from_rgb(30, 158, 64),
            amber: Color32::from_rgb(198, 122, 0),
            red: Color32::from_rgb(255, 59, 48),

            pill_blue: Color32::from_rgba_unmultiplied(0, 122, 255, 24),
            pill_green: Color32::from_rgba_unmultiplied(30, 158, 64, 24),
            pill_amber: Color32::from_rgba_unmultiplied(198, 122, 0, 24),
            pill_gray: Color32::from_rgba_unmultiplied(110, 110, 115, 24),
            pill_red: Color32::from_rgba_unmultiplied(255, 59, 48, 24),
        },
    }
}

pub fn apply_mac_theme(ctx: &egui::Context, mode: ThemeMode) {
    let p = palette(mode);
    let egui_theme = match mode {
        ThemeMode::Dark => egui::Theme::Dark,
        ThemeMode::Light => egui::Theme::Light,
    };

    let mut style = (*ctx.style_of(egui_theme)).clone();

    style.text_styles = [
        (TextStyle::Heading, FontId::new(17.0, FontFamily::Proportional)),
        (TextStyle::Body, FontId::new(13.5, FontFamily::Proportional)),
        (TextStyle::Button, FontId::new(13.0, FontFamily::Proportional)),
        (TextStyle::Small, FontId::new(11.5, FontFamily::Proportional)),
        (TextStyle::Monospace, FontId::new(12.0, FontFamily::Monospace)),
    ]
    .into();

    style.spacing.item_spacing = Vec2::new(8.0, 6.0);
    style.spacing.button_padding = Vec2::new(10.0, 5.0);
    style.spacing.window_margin = Margin::same(18);
    style.spacing.menu_margin = Margin::same(6);
    style.spacing.interact_size = Vec2::new(36.0, 26.0);
    style.spacing.scroll.floating = true;
    style.spacing.scroll.floating_width = 6.0;
    style.spacing.scroll.floating_allocated_width = 0.0;

    let v = &mut style.visuals;
    v.dark_mode = mode == ThemeMode::Dark;
    v.override_text_color = Some(p.text_primary);
    v.weak_text_color = Some(p.text_secondary);
    v.hyperlink_color = p.accent;
    v.warn_fg_color = p.amber;
    v.error_fg_color = p.red;

    v.panel_fill = p.canvas_bg;
    v.window_fill = p.elevated_bg;
    v.window_corner_radius = CornerRadius::same(12);
    v.window_stroke = Stroke::new(1.0, p.hairline);
    v.window_shadow = Shadow {
        offset: [0, 8],
        blur: 24,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if v.dark_mode { 95 } else { 32 }),
    };
    v.menu_corner_radius = CornerRadius::same(8);
    v.popup_shadow = Shadow {
        offset: [0, 4],
        blur: 14,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if v.dark_mode { 80 } else { 24 }),
    };

    v.faint_bg_color = p.row_hover;
    v.extreme_bg_color = p.control_bg;
    v.text_edit_bg_color = Some(p.control_bg);

    v.selection.bg_fill = p.accent;
    v.selection.stroke = Stroke::new(1.0, Color32::WHITE);

    v.widgets.noninteractive.bg_fill = p.elevated_bg;
    v.widgets.noninteractive.weak_bg_fill = p.elevated_bg;
    v.widgets.noninteractive.bg_stroke = Stroke::new(1.0, p.hairline);
    v.widgets.noninteractive.fg_stroke = Stroke::new(1.0, p.text_secondary);
    v.widgets.noninteractive.corner_radius = CornerRadius::same(7);
    v.widgets.noninteractive.expansion = 0.0;

    v.widgets.inactive.bg_fill = p.control_bg;
    v.widgets.inactive.weak_bg_fill = p.control_bg;
    v.widgets.inactive.bg_stroke = Stroke::new(1.0, p.hairline);
    v.widgets.inactive.fg_stroke = Stroke::new(1.0, p.text_primary);
    v.widgets.inactive.corner_radius = CornerRadius::same(7);
    v.widgets.inactive.expansion = 0.0;

    v.widgets.hovered.bg_fill = p.control_hover;
    v.widgets.hovered.weak_bg_fill = p.control_hover;
    v.widgets.hovered.bg_stroke = Stroke::new(1.0, p.hairline);
    v.widgets.hovered.fg_stroke = Stroke::new(1.0, p.text_primary);
    v.widgets.hovered.corner_radius = CornerRadius::same(7);
    v.widgets.hovered.expansion = 0.0;

    v.widgets.active.bg_fill = p.accent;
    v.widgets.active.weak_bg_fill = p.accent;
    v.widgets.active.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.active.fg_stroke = Stroke::new(1.0, Color32::WHITE);
    v.widgets.active.corner_radius = CornerRadius::same(7);
    v.widgets.active.expansion = 0.0;

    v.widgets.open.bg_fill = p.control_hover;
    v.widgets.open.weak_bg_fill = p.control_hover;
    v.widgets.open.bg_stroke = Stroke::new(1.0, p.accent);
    v.widgets.open.fg_stroke = Stroke::new(1.0, p.text_primary);
    v.widgets.open.corner_radius = CornerRadius::same(7);
    v.widgets.open.expansion = 0.0;

    ctx.set_style_of(egui_theme, style);
    ctx.set_theme(match mode {
        ThemeMode::Dark => egui::ThemePreference::Dark,
        ThemeMode::Light => egui::ThemePreference::Light,
    });
}

pub fn setup_fonts(ctx: &egui::Context) {
    #[cfg(target_os = "windows")]
    let ui_candidates: &[&str] = &[
        r"C:\Windows\Fonts\SegUIVar.ttf",
        r"C:\Windows\Fonts\segoeui.ttf",
        r"C:\Windows\Fonts\arial.ttf",
        r"C:\Windows\Fonts\tahoma.ttf",
    ];
    #[cfg(target_os = "macos")]
    let ui_candidates: &[&str] = &[
        "/System/Library/Fonts/SFNS.ttf",
        "/System/Library/Fonts/SFNSText.ttf",
        "/System/Library/Fonts/Supplemental/Arial Unicode.ttf",
        "/System/Library/Fonts/HelveticaNeue.ttc",
        "/Library/Fonts/Arial.ttf",
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let ui_candidates: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/noto/NotoSans-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/TTF/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/ubuntu/Ubuntu-R.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
    ];

    #[cfg(target_os = "windows")]
    let mono_candidates: &[&str] = &[
        r"C:\Windows\Fonts\consola.ttf",
        r"C:\Windows\Fonts\lucon.ttf",
    ];
    #[cfg(target_os = "macos")]
    let mono_candidates: &[&str] = &[
        "/System/Library/Fonts/SFNSMono.ttf",
        "/System/Library/Fonts/Menlo.ttc",
    ];
    #[cfg(not(any(target_os = "windows", target_os = "macos")))]
    let mono_candidates: &[&str] = &[
        "/usr/share/fonts/truetype/noto/NotoSansMono-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSansMono.ttf",
        "/usr/share/fonts/TTF/DejaVuSansMono.ttf",
    ];

    let mut fonts = FontDefinitions::default();
    let mut loaded_ui = false;

    for path in ui_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("sys_ui".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Proportional) {
                fam.insert(0, "sys_ui".to_owned());
            }
            loaded_ui = true;
            break;
        }
    }

    let mut loaded_mono = false;
    for path in mono_candidates {
        if let Ok(bytes) = std::fs::read(path) {
            fonts
                .font_data
                .insert("sys_mono".to_owned(), Arc::new(FontData::from_owned(bytes)));
            if let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace) {
                fam.insert(0, "sys_mono".to_owned());
            }
            loaded_mono = true;
            break;
        }
    }

    if loaded_ui
        && let Some(fam) = fonts.families.get_mut(&FontFamily::Monospace)
    {
        fam.push("sys_ui".to_owned());
    }

    if loaded_ui || loaded_mono {
        ctx.set_fonts(fonts);
    }
}

pub fn primary_button(ui: &mut Ui, p: MacPalette, label: &str) -> Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(p.accent)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7));
    ui.add(btn)
}

pub fn destructive_button(ui: &mut Ui, p: MacPalette, label: &str) -> Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(Color32::WHITE).strong())
        .fill(p.red)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(7));
    ui.add(btn)
}

pub fn subtle_button(ui: &mut Ui, p: MacPalette, label: &str) -> Response {
    let btn = egui::Button::new(egui::RichText::new(label).color(p.text_primary))
        .fill(p.control_bg)
        .stroke(Stroke::new(1.0, p.hairline))
        .corner_radius(CornerRadius::same(7));
    ui.add(btn)
}

pub fn icon_action_button(ui: &mut Ui, p: MacPalette, label: &str, enabled: bool) -> Response {
    let text_color = if enabled {
        p.text_primary
    } else {
        p.text_muted
    };
    let btn = egui::Button::new(egui::RichText::new(label).color(text_color))
        .fill(Color32::TRANSPARENT)
        .stroke(Stroke::NONE)
        .corner_radius(CornerRadius::same(6));
    ui.add_enabled(enabled, btn)
}

pub fn status_pill(ui: &mut Ui, text: &str, fg: Color32, bg: Color32) {
    egui::Frame::new()
        .fill(bg)
        .corner_radius(CornerRadius::same(10))
        .inner_margin(Margin::symmetric(8, 2))
        .show(ui, |ui| {
            ui.label(egui::RichText::new(text).color(fg).small().strong());
        });
}

pub fn thin_progress_bar(
    ui: &mut Ui,
    fraction: f32,
    fill_color: Color32,
    track_color: Color32,
    height: f32,
) {
    let width = ui.available_width().max(24.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), Sense::hover());
    let radius = height * 0.5;
    let painter = ui.painter();
    painter.rect_filled(rect, radius, track_color);

    let clamped = fraction.clamp(0.0, 1.0);
    if clamped > 0.0 {
        let fill_w = (rect.width() * clamped).max(height).min(rect.width());
        let fill_rect = Rect::from_min_size(rect.min, Vec2::new(fill_w, rect.height()));
        painter.rect_filled(fill_rect, radius, fill_color);
    }
}

pub fn segmented_control<T: Copy + PartialEq>(
    ui: &mut Ui,
    p: MacPalette,
    current: &mut T,
    items: &[(T, &str)],
) {
    egui::Frame::new()
        .fill(p.control_bg)
        .stroke(Stroke::new(1.0, p.hairline))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(2))
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 2.0;
                for &(value, label) in items {
                    let active = *current == value;
                    let fill = if active {
                        p.elevated_bg
                    } else {
                        Color32::TRANSPARENT
                    };
                    let fg = if active {
                        p.text_primary
                    } else {
                        p.text_secondary
                    };
                    let stroke = if active {
                        Stroke::new(1.0, p.hairline)
                    } else {
                        Stroke::NONE
                    };
                    let resp = ui.add(
                        egui::Button::new(egui::RichText::new(label).color(fg).small().strong())
                            .fill(fill)
                            .stroke(stroke)
                            .corner_radius(CornerRadius::same(6)),
                    );
                    if resp.clicked() {
                        *current = value;
                    }
                }
            });
        });
}

pub fn sidebar_nav_item(
    ui: &mut Ui,
    p: MacPalette,
    dot_color: Color32,
    label: &str,
    count: usize,
    selected: bool,
) -> Response {
    let width = ui.available_width();
    let height = 30.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), Sense::click());

    let bg = if selected {
        p.row_selected
    } else if resp.hovered() {
        p.row_hover
    } else {
        Color32::TRANSPARENT
    };

    if bg != Color32::TRANSPARENT {
        ui.painter().rect_filled(rect, CornerRadius::same(7), bg);
    }

    let dot_center = Pos2::new(rect.left() + 14.0, rect.center().y);
    ui.painter().circle_filled(dot_center, 4.0, dot_color);

    let text_color = if selected {
        p.text_primary
    } else {
        p.text_secondary
    };

    let font = FontId::new(13.0, FontFamily::Proportional);
    ui.painter().text(
        Pos2::new(rect.left() + 26.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        label,
        font,
        text_color,
    );

    let count_font = FontId::new(11.5, FontFamily::Proportional);
    ui.painter().text(
        Pos2::new(rect.right() - 10.0, rect.center().y),
        egui::Align2::RIGHT_CENTER,
        count.to_string(),
        count_font,
        if selected { p.accent } else { p.text_muted },
    );

    resp
}
