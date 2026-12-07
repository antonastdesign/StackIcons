use crate::config::ThemeSetting;
use egui::{Color32, CornerRadius, Stroke, ThemePreference, Visuals};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{DwmSetWindowAttribute, DWMWA_USE_IMMERSIVE_DARK_MODE};

/// Токены цветов строго в стиле WinUI 3 (Windows 11 Design Language)

pub struct WinUiPalette {
    pub nav_bg: Color32,
    pub content_bg: Color32,
    pub card_bg: Color32,
    pub card_border: Color32,
    pub accent: Color32,
    pub accent_text: Color32,
    pub text_primary: Color32,
    pub text_secondary: Color32,
    pub item_hover: Color32,
    pub item_selected: Color32,
    pub flyout_bg: Color32,
    pub flyout_border: Color32,
    pub divider: Color32,
}

impl WinUiPalette {
    pub fn from_dark_mode(is_dark: bool) -> Self {
        if is_dark {
            Self {
                nav_bg: Color32::from_rgb(32, 32, 32),          // #202020
                content_bg: Color32::from_rgb(39, 39, 39),      // #272727
                card_bg: Color32::from_rgb(45, 45, 45),         // #2D2D2D
                card_border: Color32::from_rgb(56, 56, 56),     // #383838
                accent: Color32::from_rgb(96, 205, 255),        // #60CDFF (Win11 Dark Accent)
                accent_text: Color32::from_rgb(0, 0, 0),
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(180, 180, 180),
                item_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                item_selected: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                flyout_bg: Color32::from_rgba_unmultiplied(36, 36, 40, 240),
                flyout_border: Color32::from_rgb(68, 68, 72),
                divider: Color32::from_rgb(53, 53, 53),
            }
        } else {
            Self {
                nav_bg: Color32::from_rgb(243, 243, 243),       // #F3F3F3
                content_bg: Color32::from_rgb(249, 249, 249),   // #F9F9F9
                card_bg: Color32::from_rgb(255, 255, 255),      // #FFFFFF
                card_border: Color32::from_rgb(229, 229, 229),  // #E5E5E5
                accent: Color32::from_rgb(0, 120, 212),         // #0078D4 (Win11 Light Accent)
                accent_text: Color32::from_rgb(255, 255, 255),
                text_primary: Color32::from_rgb(27, 27, 27),
                text_secondary: Color32::from_rgb(96, 96, 96),
                item_hover: Color32::from_rgba_unmultiplied(0, 0, 0, 10),
                item_selected: Color32::from_rgba_unmultiplied(0, 0, 0, 16),
                flyout_bg: Color32::from_rgba_unmultiplied(248, 248, 250, 244),
                flyout_border: Color32::from_rgb(214, 214, 218),
                divider: Color32::from_rgb(228, 228, 228),
            }
        }
    }
}

pub fn apply_theme_preference(ctx: &egui::Context, setting: ThemeSetting) {
    let pref = match setting {
        ThemeSetting::System => ThemePreference::System,
        ThemeSetting::Light => ThemePreference::Light,
        ThemeSetting::Dark => ThemePreference::Dark,
    };
    ctx.set_theme(pref);
    apply_winui_visuals(ctx);
}

pub fn apply_winui_visuals(ctx: &egui::Context) {
    let is_dark = ctx.style().visuals.dark_mode;
    let palette = WinUiPalette::from_dark_mode(is_dark);

    let mut style = (*ctx.style()).clone();
    let mut visuals = if is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    visuals.window_fill = palette.content_bg;
    visuals.panel_fill = palette.content_bg;
    visuals.extreme_bg_color = palette.card_bg;
    visuals.faint_bg_color = palette.nav_bg;

    visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);
    visuals.widgets.noninteractive.fg_stroke = Stroke::new(1.0, palette.text_primary);

    visuals.widgets.inactive.bg_fill = palette.card_bg;
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);
    visuals.widgets.inactive.fg_stroke = Stroke::new(1.0, palette.text_primary);

    visuals.widgets.hovered.bg_fill = palette.item_hover;
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);
    visuals.widgets.hovered.fg_stroke = Stroke::new(1.0, palette.text_primary);

    visuals.widgets.active.bg_fill = palette.item_selected;
    visuals.widgets.active.bg_stroke = Stroke::new(1.0, palette.accent);
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent_text);

    visuals.window_corner_radius = CornerRadius::same(10);
    visuals.popup_shadow = egui::epaint::Shadow {
        offset:[0, 4],
        blur: 16,
        spread: 0,
        color: Color32::from_rgba_unmultiplied(0, 0, 0, if is_dark { 110 } else { 45 }),
    };

    style.visuals = visuals;
    style.spacing.item_spacing = egui::vec2(8.0, 8.0);
    style.spacing.button_padding = egui::vec2(12.0, 6.0);
    ctx.set_style(style);
}

/// Перекрашивает системную шапку окна Windows 10/11 в тёмный или светлый режим
pub fn set_window_dark_titlebar(hwnd_raw: isize, is_dark: bool) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut core::ffi::c_void);
    let use_dark: i32 = if is_dark { 1 } else { 0 };
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &use_dark as *const i32 as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}
