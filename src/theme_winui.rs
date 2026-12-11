use crate::config::ThemeSetting;
use egui::{Color32, CornerRadius, Stroke, Visuals};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE, DWMSBT_MAINWINDOW,
    DWMSBT_TRANSIENTWINDOW, DWMWCP_ROUND,
};
use windows::Win32::UI::Controls::MARGINS;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackdropMaterial {
    Mica,
    Acrylic,
}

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
                 // Полупрозрачная база для просвечивания Mica в шапке и навигации
                nav_bg: Color32::from_rgba_unmultiplied(28, 28, 30, 150),
                // Приподнятый слой контента (LayerOnMicaBaseAltFillColorDefault)
                content_bg: Color32::from_rgba_unmultiplied(39, 39, 42, 228),
                card_bg: Color32::from_rgba_unmultiplied(48, 48, 52, 235),
                card_border: Color32::from_rgba_unmultiplied(255, 255, 255, 18),
                accent: Color32::from_rgb(96, 205, 255),
                accent_text: Color32::from_rgb(0, 0, 0),
                text_primary: Color32::from_rgb(255, 255, 255),
                text_secondary: Color32::from_rgb(190, 190, 190),
                item_hover: Color32::from_rgba_unmultiplied(255, 255, 255, 14),
                item_selected: Color32::from_rgba_unmultiplied(255, 255, 255, 22),
                flyout_bg: Color32::from_rgba_unmultiplied(34, 34, 38, 246),
                flyout_border: Color32::from_rgba_unmultiplied(255, 255, 255, 32),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 16),
            }
        } else {
            Self {
                nav_bg: Color32::from_rgba_unmultiplied(243, 243, 245, 165),
                content_bg: Color32::from_rgba_unmultiplied(249, 249, 251, 235),
                card_bg: Color32::from_rgba_unmultiplied(255, 255, 255, 242),
                card_border: Color32::from_rgba_unmultiplied(0, 0, 0, 16),
                accent: Color32::from_rgb(0, 120, 212),
                accent_text: Color32::from_rgb(255, 255, 255),
                text_primary: Color32::from_rgb(27, 27, 27),
                text_secondary: Color32::from_rgb(96, 96, 96),
                item_hover: Color32::from_rgba_unmultiplied(0, 0, 0, 12),
                item_selected: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
                flyout_bg: Color32::from_rgba_unmultiplied(250, 250, 252, 246),
                flyout_border: Color32::from_rgba_unmultiplied(0, 0, 0, 26),
                divider: Color32::from_rgba_unmultiplied(0, 0, 0, 14),
            }
        }
    }
}

pub fn apply_theme_preference(ctx: &egui::Context, pref: ThemeSetting) {
    let theme = match pref {
        ThemeSetting::System => egui::ThemePreference::System,
        ThemeSetting::Light => egui::ThemePreference::Light,
        ThemeSetting::Dark => egui::ThemePreference::Dark,
    };
    ctx.set_theme(theme);
    apply_winui_visuals(ctx);
}

pub fn apply_winui_visuals(ctx: &egui::Context) {
    let is_dark = ctx.style().visuals.dark_mode;
    let palette = WinUiPalette::from_dark_mode(is_dark);
    let mut visuals = if is_dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };

    // Плотный фон для всплывающих подсказок (ToolTip), чтобы текст при наведении не сливался с фоном
    visuals.window_fill = if is_dark {
        Color32::from_rgb(44, 44, 48)
    } else {
        Color32::from_rgb(252, 252, 254)
    };
    visuals.window_stroke = Stroke::new(1.0, palette.flyout_border);
    visuals.window_corner_radius = CornerRadius::same(6);
    visuals.override_text_color = Some(palette.text_primary);


    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = if is_dark {
        Color32::from_rgb(55, 55, 58)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(6);

    visuals.widgets.hovered.bg_fill = if is_dark {
        Color32::from_rgb(66, 66, 70)
    } else {
        Color32::from_rgb(242, 242, 245)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(6);

    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.corner_radius = CornerRadius::same(6);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent_text);

    ctx.set_visuals(visuals);
}

pub fn apply_winui_backdrop(hwnd_raw: isize, is_dark: bool, material: BackdropMaterial) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        let dark_val: i32 = if is_dark { 1 } else { 0 };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            &dark_val as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        let corner_pref = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

                // Для Mica в Windows 11 достаточно cyTopHeight: 1 — это включает Mica без системных кнопок заголовка
        let margins = match material {
            BackdropMaterial::Mica => MARGINS {
                cxLeftWidth: 0,
                cxRightWidth: 0,
                cyTopHeight: 1,
                cyBottomHeight: 0,
            },
            BackdropMaterial::Acrylic => MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            },
        };
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

        let backdrop_type = match material {
            BackdropMaterial::Mica => DWMSBT_MAINWINDOW.0,
            BackdropMaterial::Acrylic => DWMSBT_TRANSIENTWINDOW.0,
        };
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &backdrop_type as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );
    }
}
