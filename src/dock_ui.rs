use crate::config::{AppConfig, DockPosition};
use crate::desktop_icons::restore_stacks_to_desktop;
use crate::icons::IconCache;
use crate::layout::get_cursor_and_work_area;
use crate::theme_winui::{apply_dock_acrylic, apply_theme_preference, WinUiPalette};

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::process::Command;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, SetForegroundWindow,
    SetWindowLongPtrW, SetWindowPos, ShowWindow, GWLP_HWNDPARENT, HWND_BOTTOM, SWP_NOACTIVATE,
    SWP_NOMOVE, SWP_NOSIZE, SWP_SHOWWINDOW, SW_RESTORE,
};

pub struct DockApp {
    config: AppConfig,
    icon_cache: IconCache,
    positioned: bool,
    desktop_attached: bool,
    last_dark_state: Option<bool>,
}

impl DockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        Self {
            config,
            icon_cache: IconCache::default(),
            positioned: false,
            desktop_attached: false,
            last_dark_state: None,
        }
    }

    fn open_stack(&self, stack_id: &str) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).args(["--stack", stack_id]).spawn();
        }
    }

    fn open_settings(&self) {
        unsafe {
            let title = wide_literal("Stack Icons — Менеджер стеков");
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !hwnd.is_invalid() {
                    let _ = ShowWindow(hwnd, SW_RESTORE);
                    let _ = SetForegroundWindow(hwnd);
                    return;
                }
            }
        }

        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
    }
}

impl eframe::App for DockApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0_f32; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let fresh = AppConfig::load();
        if !fresh.dock_mode {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }
        if fresh.theme != self.config.theme {
            apply_theme_preference(ctx, fresh.theme);
        }
        let need_reposition = !self.positioned
            || fresh.stacks.len() != self.config.stacks.len()
            || fresh.dock_position != self.config.dock_position
            || (fresh.dock_margin - self.config.dock_margin).abs() > 0.5;
        self.config = fresh;

        let is_horizontal = matches!(
            self.config.dock_position,
            DockPosition::Bottom | DockPosition::Top
        );

                let item_count = self.config.stacks.len().max(1);
        let btn_size = 44.0;
        let gear_btn_w = 34.0;
        let gap = 6.0;
        let padding = 8.0;
        let sep_size = 8.0;

        let length = padding * 2.0
            + item_count as f32 * btn_size
            + (item_count.saturating_sub(1)) as f32 * gap
            + gap
            + sep_size
            + gap
            + gear_btn_w;
        let thickness = btn_size + padding * 2.0;


        let win_size = if is_horizontal {
            Vec2::new(length, thickness)
        } else {
            Vec2::new(thickness, length)
        };

        if need_reposition {
            let ppp = ctx.pixels_per_point();
            let (_, work) = get_cursor_and_work_area(ppp);
            let margin = self.config.dock_margin.clamp(6.0, 250.0);

            let pos = match self.config.dock_position {
                DockPosition::Bottom => Pos2::new(
                    work.center().x - win_size.x * 0.5,
                    work.max.y - win_size.y - margin,
                ),
                DockPosition::Top => Pos2::new(
                    work.center().x - win_size.x * 0.5,
                    work.min.y + margin,
                ),
                DockPosition::Left => Pos2::new(
                    work.min.x + margin,
                    work.center().y - win_size.y * 0.5,
                ),
                DockPosition::Right => Pos2::new(
                    work.max.x - win_size.x - margin,
                    work.center().y - win_size.y * 0.5,
                ),
            };

            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(win_size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            self.positioned = true;
        }

        // Привязываем окно Дока к рабочему столу, чтобы оно было видно только на нём
        if !self.desktop_attached {
            if attach_dock_to_desktop() {
                self.desktop_attached = true;
            }
        } else {
            keep_dock_on_desktop_layer();
        }

             // Применяем нативное матовое размытие Acrylic при старте или смене темы
     let is_dark = ctx.style().visuals.dark_mode;
     if self.last_dark_state != Some(is_dark) {
         if let Some(dock_hwnd) = unsafe { find_stack_dock_hwnd() } {
             apply_dock_acrylic(dock_hwnd.0 as isize, is_dark);
             self.last_dark_state = Some(is_dark);
         }
     }

     let palette = WinUiPalette::from_dark_mode(is_dark);
     let exe_path = std::env::current_exe().unwrap_or_default();

     egui::CentralPanel::default()
         .frame(egui::Frame::NONE)
         .show(ctx, |ui| {
             let panel_rect = ui.max_rect().shrink(1.0);

             // Внутри рисуем только тонкую рамку WinUI 3 — сам фон размывается через Acrylic
             ui.painter().rect(
                 panel_rect,
                 CornerRadius::same(8),
                 Color32::TRANSPARENT,
                 Stroke::new(1.0, palette.flyout_border),
                 egui::StrokeKind::Inside,
             );


                let bg_resp =
                    ui.interact(panel_rect, ui.id().with("dock_ctx_menu"), Sense::click());
                bg_resp.context_menu(|ui| {
                    if ui.button("⚙  Настроить стеки").clicked() {
                        self.open_settings();
                    }
                    if ui.button("🖥  Вернуть ярлыки на рабочий стол").clicked() {
                        let _ = restore_stacks_to_desktop(&mut self.config);
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                let inner = panel_rect.shrink(padding - 1.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

                let stacks_snapshot = self.config.stacks.clone();
                let mut stack_to_open: Option<String> = None;
                let mut open_settings_clicked = false;

                let mut render_items = |ui: &mut egui::Ui, icon_cache: &mut IconCache| {
                    for stack in &stacks_snapshot {
                        let (btn_rect, resp) =
                            ui.allocate_exact_size(Vec2::splat(btn_size), Sense::click());

                        if resp.hovered() {
                            ui.painter().rect(
                                btn_rect,
                                CornerRadius::same(6),
                                palette.item_hover,
                                Stroke::new(1.0, palette.card_border),
                                egui::StrokeKind::Inside,
                            );
                        }

                        if let Some(tex) = icon_cache.get_or_load_custom_icon(
                            ctx,
                            stack.icon_path.as_ref(),
                            stack.icon_index,
                            &exe_path,
                        ) {
                            let icon_rect = btn_rect.shrink(6.0);
                            ui.painter().image(
                                tex.id(),
                                icon_rect,
                                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                Color32::WHITE,
                            );
                        }

                        if resp.clicked() {
                            stack_to_open = Some(stack.id.clone());
                        }

                        resp.on_hover_text(&stack.name);
                    }

                    let (sep_rect, _) = ui.allocate_exact_size(
                        if is_horizontal {
                            Vec2::new(8.0, btn_size)
                        } else {
                            Vec2::new(btn_size, 8.0)
                        },
                        Sense::hover(),
                    );
                    if is_horizontal {
                        ui.painter().line_segment(
                            [
                                Pos2::new(sep_rect.center().x, sep_rect.min.y + 8.0),
                                Pos2::new(sep_rect.center().x, sep_rect.max.y - 8.0),
                            ],
                            Stroke::new(1.0, palette.divider),
                        );
                    } else {
                        ui.painter().line_segment(
                            [
                                Pos2::new(sep_rect.min.x + 8.0, sep_rect.center().y),
                                Pos2::new(sep_rect.max.x - 8.0, sep_rect.center().y),
                            ],
                            Stroke::new(1.0, palette.divider),
                        );
                    }

                                        let gear_size = if is_horizontal {
                        Vec2::new(gear_btn_w, btn_size)
                    } else {
                        Vec2::new(btn_size, gear_btn_w)
                    };
                    let (gear_rect, gear_resp) =
                        ui.allocate_exact_size(gear_size, Sense::click());
                    if gear_resp.hovered() {
                        ui.painter().rect(
                            gear_rect,
                            CornerRadius::same(6),
                            palette.item_hover,
                            Stroke::new(1.0, palette.card_border),
                            egui::StrokeKind::Inside,
                        );
}
let gear_color = if gear_resp.hovered() {
palette.text_primary
} else {
palette.text_secondary
};
paint_winui_gear(ui.painter(), gear_rect.center(), 8.5, gear_color);
if gear_resp.clicked() {
open_settings_clicked = true;
}
gear_resp.on_hover_text("Настроить стеки");
};
if is_horizontal {
child.horizontal(|ui| {
ui.spacing_mut().item_spacing = Vec2::splat(gap);
render_items(ui, &mut self.icon_cache);
});
} else {
child.vertical(|ui| {
ui.spacing_mut().item_spacing = Vec2::splat(gap);
render_items(ui, &mut self.icon_cache);
});
}
if let Some(id) = stack_to_open {
self.open_stack(&id);
}
if open_settings_clicked {
self.open_settings();
}
});
}
}
fn wide_literal(s: &str) -> Vec<u16> {
s.encode_utf16().chain(std::iter::once(0)).collect()
}
/// Находит окно нашего Дока по заголовку "StackDock"
unsafe fn find_stack_dock_hwnd() -> Option<HWND> {
let title = wide_literal("StackDock");
let hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok()?;
if hwnd.is_invalid() {
None
} else {
Some(hwnd)
}
}
/// Находит системный контейнер рабочего стола (WorkerW с SHELLDLL_DefView или Progman)
unsafe fn find_desktop_owner_hwnd() -> Option<HWND> {
let mut found_host = HWND::default();
extern "system" fn enum_proc(hwnd: HWND, lparam: LPARAM) -> BOOL {
unsafe {
let defview_cls = wide_literal("SHELLDLL_DefView");
if let Ok(def_view) =
FindWindowExW(hwnd, None, PCWSTR(defview_cls.as_ptr()), PCWSTR::null())
{
if !def_view.is_invalid() {
*(lparam.0 as *mut HWND) = hwnd;
return BOOL(0);
}
}
BOOL(1)
}
}
let _ = EnumWindows(Some(enum_proc), LPARAM(&mut found_host as *mut _ as isize));
if !found_host.is_invalid() {
return Some(found_host);
}
let progman_cls = wide_literal("Progman");
FindWindowW(PCWSTR(progman_cls.as_ptr()), PCWSTR::null())
.ok()
.filter(|h| !h.is_invalid())
}
/// Назначает рабочий стол владельцем (Owner) окна Дока и опускает его на нижний слой Z-order
fn attach_dock_to_desktop() -> bool {
unsafe {
let Some(dock_hwnd) = find_stack_dock_hwnd() else {
return false;
};
let Some(desktop_hwnd) = find_desktop_owner_hwnd() else {
return false;
};
let mut cls_buf = [0u16; 64];
let _ = GetClassNameW(desktop_hwnd, &mut cls_buf);
SetWindowLongPtrW(dock_hwnd, GWLP_HWNDPARENT, desktop_hwnd.0 as isize);
let _ = SetWindowPos(
dock_hwnd,
HWND_BOTTOM,
0,
0,
0,
0,
SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
);
true
}
}
/// Удерживает Док строго на уровне рабочего стола (под окнами программ, но поверх обоев)
fn keep_dock_on_desktop_layer() {
unsafe {
if let Some(dock_hwnd) = find_stack_dock_hwnd() {
let _ = SetWindowPos(
dock_hwnd,
HWND_BOTTOM,
0,
0,
0,
0,
SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
);
}
}
}
/// Отрисовывает векторную контурную шестерёнку в стиле Fluent / WinUI 3
fn paint_winui_gear(painter: &egui::Painter, center: Pos2, radius: f32, color: Color32) {
let teeth = 8;
let steps = teeth * 4;
let r_outer = radius;
let r_inner = radius * 0.76;
let mut pts = Vec::with_capacity(steps);
for i in 0..steps {
let angle = (i as f32 / steps as f32) * std::f32::consts::TAU;
let phase = i % 4;
let r = if phase == 0 || phase == 1 {
r_outer
} else {
r_inner
};
pts.push(Pos2::new(
center.x + r * angle.cos(),
center.y + r * angle.sin(),
));
}
let stroke = Stroke::new(1.35, color);
painter.add(egui::epaint::PathShape::closed_line(pts, stroke));
painter.circle_stroke(center, radius * 0.34, stroke);
}