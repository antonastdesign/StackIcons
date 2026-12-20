use crate::config::ThemeSetting;
use egui::{Color32, CornerRadius, Stroke, Visuals};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND,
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
            let (accent, accent_text) = compute_winui_accent(true);

            Self {
                // Глубокий тёмный фон боковой панели (как под пунктом Motion)
                nav_bg: Color32::from_rgba_unmultiplied(28, 32, 36, 0),
                content_bg: Color32::from_rgba_unmultiplied(36, 40, 44, 128),
                card_bg: Color32::from_rgba_unmultiplied(44, 48, 53, 245),
                card_border: Color32::from_rgba_unmultiplied(255, 255, 255, 0),
                accent,
                accent_text,
                text_primary: Color32::from_rgb(245, 247, 250),
                text_secondary: Color32::from_rgb(158, 164, 172),
                // Мягкая графитовая плашка при наведении (как у Menus & toolbars)
                item_hover: Color32::from_rgba_unmultiplied(46, 51, 56, 220),
                // Активный выбранный пункт
                item_selected: Color32::from_rgba_unmultiplied(52, 57, 63, 235),
                flyout_bg: Color32::from_rgba_unmultiplied(40, 44, 49, 235),
                flyout_border: Color32::from_rgba_unmultiplied(255, 255, 255, 0),
                divider: Color32::from_rgba_unmultiplied(255, 255, 255, 10),
            }
        } else {
            let (accent, accent_text) = compute_winui_accent(false);

            Self {
                // Более глубокий серо-голубой тон Mica для шапки и левого меню
                nav_bg: Color32::from_rgba_unmultiplied(234, 238, 242, 225),
                // Яркая почти белая рабочая область справа (LayerOnMicaBaseAlt)
                content_bg: Color32::from_rgba_unmultiplied(250, 251, 252, 252),
                // Чисто белые карточки поверх рабочей области
                card_bg: Color32::from_rgb(255, 255, 255),
                card_border: Color32::from_rgba_unmultiplied(0, 0, 0, 12),
                accent,
                accent_text,
                text_primary: Color32::from_rgb(26, 28, 30),
                text_secondary: Color32::from_rgb(95, 100, 106),
                // Плашка при наведении в левом меню
                item_hover: Color32::from_rgba_unmultiplied(222, 227, 232, 235),
                // Активный выбранный пункт
                item_selected: Color32::from_rgba_unmultiplied(216, 222, 228, 245),
                flyout_bg: Color32::from_rgb(252, 252, 253),
                flyout_border: Color32::from_rgba_unmultiplied(0, 0, 0, 18),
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

    visuals.window_fill = palette.flyout_bg;
    visuals.window_stroke = Stroke::new(1.0, palette.flyout_border);
    visuals.window_corner_radius = CornerRadius::same(8);
    visuals.override_text_color = Some(palette.text_primary);

    visuals.panel_fill = Color32::TRANSPARENT;
    visuals.widgets.noninteractive.bg_fill = palette.card_bg;
    visuals.widgets.noninteractive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.noninteractive.corner_radius = CornerRadius::same(6);

    visuals.widgets.inactive.bg_fill = if is_dark {
        Color32::from_rgb(53, 53, 53)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.inactive.corner_radius = CornerRadius::same(5);

    visuals.widgets.hovered.bg_fill = if is_dark {
        Color32::from_rgb(62, 62, 62)
    } else {
        Color32::from_rgb(245, 245, 245)
    };
    visuals.widgets.hovered.bg_stroke = Stroke::new(1.0, palette.card_border);
    visuals.widgets.hovered.corner_radius = CornerRadius::same(5);

    visuals.widgets.active.bg_fill = palette.accent;
    visuals.widgets.active.corner_radius = CornerRadius::same(5);

    visuals.selection.bg_fill = palette.accent;
    visuals.selection.stroke = Stroke::new(1.0, palette.accent_text);

    ctx.set_visuals(visuals);
}

pub fn apply_winui_backdrop(hwnd_raw: isize, is_dark: bool, material: BackdropMaterial) {
    if hwnd_raw == 0 {
        return;
    }
    match material {
        BackdropMaterial::Acrylic => {
            apply_dock_acrylic(hwnd_raw, is_dark);
        }
        BackdropMaterial::Mica => {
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

                let margins = MARGINS {
                    cxLeftWidth: 0,
                    cxRightWidth: 0,
                    cyTopHeight: 1,
                    cyBottomHeight: 0,
                };
                let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);

                let backdrop_type = DWMSBT_MAINWINDOW.0;
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    &backdrop_type as *const _ as *const _,
                    std::mem::size_of::<i32>() as u32,
                );
            }
        }
    }
}
#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32, // Формат 0xAABBGGRR
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut std::ffi::c_void,
    cb_data: usize,
}

/// Включает настоящее матовое размытие Acrylic для панели Дока (Windows 10 и Windows 11)
pub fn apply_dock_acrylic(hwnd_raw: isize, is_dark: bool) {
    if hwnd_raw == 0 {
        return;
    }
    let hwnd = HWND(hwnd_raw as *mut _);
    unsafe {
        // 1. Включаем скругление углов окна в Windows 11 (8 px)
        let corner_pref = DWMWCP_ROUND.0;
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_WINDOW_CORNER_PREFERENCE,
            &corner_pref as *const _ as *const _,
            std::mem::size_of::<i32>() as u32,
        );

        // 3. Включаем ACCENT_ENABLE_ACRYLICBLURBEHIND (4) с тонировкой под тему
        type SetWindowCompositionAttributeFn =
            unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> i32;

        let user32_name: Vec<u16> = "user32.dll\0".encode_utf16().collect();
        if let Ok(hmodule) = windows::Win32::System::LibraryLoader::GetModuleHandleW(
            windows::core::PCWSTR(user32_name.as_ptr()),
        ) {
            if let Some(proc) = windows::Win32::System::LibraryLoader::GetProcAddress(
                hmodule,
                windows::core::s!("SetWindowCompositionAttribute"),
            ) {
                let set_wca: SetWindowCompositionAttributeFn = std::mem::transmute(proc);

                // Тонировка стекла в формате 0xAABBGGRR (AA = прозрачность тона)
                let gradient_color: u32 = if is_dark {
                    0xB826221E // Тёмное матовое стекло (~72% тонировки)
                } else {
                    0xCCFAF7F5 // Светлое матовое стекло (~80% тонировки)
                };

                let mut policy = AccentPolicy {
                    accent_state: 4, // ACCENT_ENABLE_ACRYLICBLURBEHIND
                    accent_flags: 2,
                    gradient_color,
                    animation_id: 0,
                };

                let mut data = WindowCompositionAttribData {
                    attrib: 19, // WCA_ACCENT_POLICY
                    pv_data: &mut policy as *mut _ as *mut std::ffi::c_void,
                    cb_data: std::mem::size_of::<AccentPolicy>(),
                };

                let _ = set_wca(hwnd, &mut data);
            }
        }
    }
}
/// Читает системный акцентный цвет Windows 10/11 из реестра (HKCU\Software\Microsoft\Windows\DWM\AccentColor)
fn read_windows_accent_color() -> Option<(u8, u8, u8)> {
    use windows::core::w;
    use windows::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_DWORD};

    unsafe {
        let mut value: u32 = 0;
        let mut size = std::mem::size_of::<u32>() as u32;
        let status = RegGetValueW(
            HKEY_CURRENT_USER,
            w!("Software\\Microsoft\\Windows\\DWM"),
            w!("AccentColor"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut _ as *mut _),
            Some(&mut size),
        );
        if status.is_ok() {
            // Формат в реестре Windows: 0xAABBGGRR
            let r = (value & 0xFF) as u8;
            let g = ((value >> 8) & 0xFF) as u8;
            let b = ((value >> 16) & 0xFF) as u8;
            Some((r, g, b))
        } else {
            None
        }
    }
}

fn compute_winui_accent(is_dark: bool) -> (Color32, Color32) {
    let Some((r, g, b)) = read_windows_accent_color() else {
        return if is_dark {
            (Color32::from_rgb(96, 205, 255), Color32::from_rgb(0, 0, 0))
        } else {
            (
                Color32::from_rgb(0, 103, 192),
                Color32::from_rgb(255, 255, 255),
            )
        };
    };

    // В тёмной теме немного осветляем базовый цвет для контраста (как в WinUI 3 AccentLight2)
    let (adj_r, adj_g, adj_b) = if is_dark {
        let lighten = |c: u8| -> u8 { (c as f32 + (255.0 - c as f32) * 0.28).round() as u8 };
        (lighten(r), lighten(g), lighten(b))
    } else {
        (r, g, b)
    };

    let accent = Color32::from_rgb(adj_r, adj_g, adj_b);
    // Вычисляем относительную яркость для выбора чёрного или белого текста на кнопке
    let luminance = 0.299 * adj_r as f32 + 0.587 * adj_g as f32 + 0.114 * adj_b as f32;
    let accent_text = if luminance > 145.0 {
        Color32::from_rgb(0, 0, 0)
    } else {
        Color32::from_rgb(255, 255, 255)
    };

    (accent, accent_text)
}
