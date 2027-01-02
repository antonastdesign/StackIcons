use crate::config::{AppConfig, DockPosition, StackOpenTrigger};
use crate::desktop_icons::restore_stacks_to_desktop;
use crate::i18n::{resolve_lang, tr};
use crate::icons::IconCache;
use crate::layout::get_cursor_and_work_area;
use crate::theme_winui::{
    apply_theme_preference, apply_winui_backdrop, BackdropMaterial, WinUiPalette,
};

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::process::Command;
use windows::core::PCWSTR;
use windows::Win32::Foundation::{BOOL, HWND, LPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    EnumWindows, FindWindowExW, FindWindowW, GetClassNameW, SetForegroundWindow, SetWindowLongPtrW,
    SetWindowPos, ShowWindow, GWLP_HWNDPARENT, HWND_BOTTOM, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE,
    SWP_SHOWWINDOW, SW_RESTORE,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum DockMenuKind {
    DockBackground,
    RecycleBin,
}

#[derive(Clone, Copy)]
struct DockContextMenuState {
    kind: DockMenuKind,
    screen_pos: Pos2,
    opened_at: std::time::Instant,
}

pub struct DockApp {
    config: AppConfig,
    icon_cache: IconCache,
    positioned: bool,
    desktop_attached: bool,
    last_dark_state: Option<bool>,
    active_stack: Option<(String, std::process::Child)>,
    last_config_modified: Option<std::time::SystemTime>,
    dock_pos: Pos2,
    recycle_empty_tex: Option<egui::TextureHandle>,
    recycle_full_tex: Option<egui::TextureHandle>,
    recycle_is_full: bool,
    ctx_menu: Option<DockContextMenuState>,
    last_hovered_stack: Option<String>,
}

impl DockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        register_fluent_icons_font(&cc.egui_ctx);

        let last_config_modified = std::fs::metadata(AppConfig::config_path())
            .and_then(|m| m.modified())
            .ok();
        Self {
            config,
            icon_cache: IconCache::default(),
            positioned: false,
            desktop_attached: false,
            last_dark_state: None,
            active_stack: None,
            last_config_modified,
            dock_pos: Pos2::ZERO,
            recycle_empty_tex: None,
            recycle_full_tex: None,
            recycle_is_full: is_recycle_bin_full(),
            ctx_menu: None,
            last_hovered_stack: None,
        }
    }
    fn toggle_stack(&mut self, stack_id: &str) {
        // Проверяем, не закрылся ли предыдущий стек сам (по клику на рабочий стол или запуску ярлыка)
        let mut was_same_open = false;
        if let Some((prev_id, mut child)) = self.active_stack.take() {
            let is_still_running = matches!(child.try_wait(), Ok(None));
            if is_still_running {
                let _ = child.kill();
                let _ = child.wait();
                if prev_id == stack_id {
                    was_same_open = true;
                }
            }
        }

        // Если кликнули по той же самой уже открытой иконке — просто закрываем её и выходим
        if was_same_open {
            return;
        }

        if let Ok(exe) = std::env::current_exe() {
            if let Ok(child) = Command::new(exe).args(["--stack", stack_id]).spawn() {
                self.active_stack = Some((stack_id.to_string(), child));
            }
        }
    }

    fn open_settings(&self) {
        let t = tr(resolve_lang(self.config.language));
        unsafe {
            let title = wide_literal(t.window_title);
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
        // Планируем фоновую проверку изменений конфига и статуса Корзины
        ctx.request_repaint_after(std::time::Duration::from_millis(350));
        self.recycle_is_full = is_recycle_bin_full();

        // Если stacks.json обновился из окна настроек — мгновенно применяем изменения
        if let Ok(meta) = std::fs::metadata(AppConfig::config_path()) {
            if let Ok(modified) = meta.modified() {
                if self.last_config_modified != Some(modified) {
                    self.last_config_modified = Some(modified);
                    self.config = AppConfig::load();
                    if !self.config.dock_mode {
                        std::process::exit(0);
                    }
                    apply_theme_preference(ctx, self.config.theme);
                    self.positioned = false; // Заставляем Док сразу пересчитать позицию, отступ и размер
                }
            }
        }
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
            || fresh.dock_recycle_bin != self.config.dock_recycle_bin
            || fresh.dock_show_labels != self.config.dock_show_labels
            || fresh.dock_position != self.config.dock_position
            || (fresh.dock_margin - self.config.dock_margin).abs() > 0.5;
        self.config = fresh;
        let t = tr(resolve_lang(self.config.language));

        let is_horizontal = matches!(
            self.config.dock_position,
            DockPosition::Bottom | DockPosition::Top
        );

        let item_count = self.config.stacks.len().max(1);
        let show_labels = is_horizontal && self.config.dock_show_labels;
        let (btn_w, btn_h) = if show_labels {
            (68.0, 60.0)
        } else {
            (44.0, 44.0)
        };
        let gear_btn_w = 34.0;
        let gap = 6.0;
        let padding = 8.0;
        let sep_size = 8.0;

        let recycle_extra = if self.config.dock_recycle_bin {
            btn_w + gap
        } else {
            0.0
        };

        let length = padding * 2.0
            + item_count as f32 * btn_w
            + (item_count.saturating_sub(1)) as f32 * gap
            + recycle_extra
            + gap
            + sep_size
            + gap
            + gear_btn_w;
        let thickness = btn_h + padding * 2.0;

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
                DockPosition::Top => {
                    Pos2::new(work.center().x - win_size.x * 0.5, work.min.y + margin)
                }
                DockPosition::Left => {
                    Pos2::new(work.min.x + margin, work.center().y - win_size.y * 0.5)
                }
                DockPosition::Right => Pos2::new(
                    work.max.x - win_size.x - margin,
                    work.center().y - win_size.y * 0.5,
                ),
            };

            ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(win_size));
            ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(pos));
            self.dock_pos = pos;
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
                apply_winui_backdrop(dock_hwnd.0 as isize, is_dark, BackdropMaterial::Acrylic);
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

                let bg_resp = ui.interact(panel_rect, ui.id().with("dock_bg"), Sense::click());
                if bg_resp.secondary_clicked() {
                    if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
                        self.ctx_menu = Some(DockContextMenuState {
                            kind: DockMenuKind::DockBackground,
                            screen_pos: self.dock_pos + pointer.to_vec2(),
                            opened_at: std::time::Instant::now(),
                        });
                    }
                }

                let inner = panel_rect.shrink(padding - 1.0);
                let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));

                let stacks_snapshot = self.config.stacks.clone();

                let mut stack_to_open: Option<String> = None;
                let mut open_settings_clicked = false;
                let mut hovered_tooltip: Option<(String, Rect)> = None;

                let mut render_items = |ui: &mut egui::Ui, icon_cache: &mut IconCache| {
                    for stack in &stacks_snapshot {
                        let (btn_rect, resp) =
                            ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click());

                        if resp.hovered() {
                            ui.painter().rect(
                                btn_rect,
                                CornerRadius::same(6),
                                palette.item_hover,
                                Stroke::new(1.0, palette.card_border),
                                egui::StrokeKind::Inside,
                            );
                        }

                        let tex = icon_cache.get_or_load_custom_icon(
                            ctx,
                            stack.icon_path.as_ref(),
                            stack.icon_index,
                            &exe_path,
                        );
                        draw_dock_item_content(
                            ui.painter(),
                            btn_rect,
                            tex.as_ref(),
                            &stack.name,
                            show_labels,
                            1.0,
                            palette.text_primary,
                        );

                        let triggered = match self.config.stack_open_trigger {
                            StackOpenTrigger::Hover => {
                                resp.hovered()
                                    && self.last_hovered_stack.as_deref() != Some(stack.id.as_str())
                            }
                            StackOpenTrigger::SingleClick => resp.clicked(),
                            StackOpenTrigger::DoubleClick => resp.double_clicked(),
                        };

                        if triggered {
                            stack_to_open = Some(stack.id.clone());
                            self.ctx_menu = None;
                        }

                        if resp.hovered() {
                            hovered_tooltip = Some((stack.name.clone(), btn_rect));
                        }
                    }

                    // Системная Корзина (если включена опция «Переместить Корзину в Док»)
                    if self.config.dock_recycle_bin {
                        let (bin_rect, bin_resp) =
                            ui.allocate_exact_size(Vec2::new(btn_w, btn_h), Sense::click());

                        if bin_resp.hovered() {
                            ui.painter().rect(
                                bin_rect,
                                CornerRadius::same(6),
                                palette.item_hover,
                                Stroke::new(1.0, palette.card_border),
                                egui::StrokeKind::Inside,
                            );
                        }

                        if self.recycle_empty_tex.is_none() {
                            self.recycle_empty_tex = load_stock_recycle_icon(ctx, false);
                        }
                        if self.recycle_full_tex.is_none() {
                            self.recycle_full_tex = load_stock_recycle_icon(ctx, true);
                        }

                        let active_tex = if self.recycle_is_full {
                            self.recycle_full_tex
                                .as_ref()
                                .or(self.recycle_empty_tex.as_ref())
                        } else {
                            self.recycle_empty_tex.as_ref()
                        };

                        draw_dock_item_content(
                            ui.painter(),
                            bin_rect,
                            active_tex,
                            t.recycle_bin_short,
                            show_labels,
                            0.82,
                            palette.text_primary,
                        );

                        if bin_resp.clicked() {
                            self.ctx_menu = None;
                            let _ = Command::new("explorer.exe")
                                .arg("shell:RecycleBinFolder")
                                .spawn();
                        }

                        if bin_resp.secondary_clicked() {
                            if let Some(pointer) = ctx.input(|i| i.pointer.interact_pos()) {
                                self.ctx_menu = Some(DockContextMenuState {
                                    kind: DockMenuKind::RecycleBin,
                                    screen_pos: self.dock_pos + pointer.to_vec2(),
                                    opened_at: std::time::Instant::now(),
                                });
                            }
                        }

                        if bin_resp.hovered() {
                            let tip = if self.recycle_is_full {
                                t.recycle_bin_full
                            } else {
                                t.recycle_bin_empty
                            };
                            hovered_tooltip = Some((tip.to_string(), bin_rect));
                        }
                    }

                    let (sep_rect, _) = ui.allocate_exact_size(
                        if is_horizontal {
                            Vec2::new(8.0, btn_h)
                        } else {
                            Vec2::new(btn_w, 8.0)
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
                        Vec2::new(gear_btn_w, btn_h)
                    } else {
                        Vec2::new(btn_w, gear_btn_w)
                    };
                    let (gear_rect, gear_resp) = ui.allocate_exact_size(gear_size, Sense::click());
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
                        self.ctx_menu = None;
                    }
                    if gear_resp.hovered() {
                        hovered_tooltip = Some((t.configure_stacks.to_string(), gear_rect));
                    }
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

                self.last_hovered_stack = hovered_tooltip.as_ref().and_then(|(name, _)| {
                    self.config
                        .stacks
                        .iter()
                        .find(|s| s.name == *name)
                        .map(|s| s.id.clone())
                });

                if let Some(id) = stack_to_open {
                    self.toggle_stack(&id);
                }
                if open_settings_clicked {
                    self.open_settings();
                }
                render_dock_tooltip(
                    ctx,
                    hovered_tooltip,
                    self.dock_pos,
                    self.config.dock_position,
                    &palette,
                );
                render_dock_context_menu(ctx, &mut self.ctx_menu, &mut self.config, &palette, t);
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
/// Выносная подсказка WinUI 3 для Дока (не обрезается при расположении слева или справа)
fn render_dock_tooltip(
    ctx: &egui::Context,
    hovered: Option<(String, Rect)>,
    dock_pos: Pos2,
    dock_side: DockPosition,
    palette: &WinUiPalette,
) {
    let tooltip_id = egui::ViewportId::from_hash_of("dock_external_tooltip");
    let Some((text, btn_rect)) = hovered else {
        return;
    };

    let galley = ctx
        .fonts(|f| f.layout_no_wrap(text, egui::FontId::proportional(12.5), palette.text_primary));
    let tip_size = galley.size() + Vec2::new(18.0, 10.0);
    let gap = 8.0;

    let btn_screen = btn_rect.translate(dock_pos.to_vec2());
    let tip_pos = match dock_side {
        DockPosition::Left => Pos2::new(
            btn_screen.max.x + gap,
            btn_screen.center().y - tip_size.y * 0.5,
        ),
        DockPosition::Right => Pos2::new(
            btn_screen.min.x - tip_size.x - gap,
            btn_screen.center().y - tip_size.y * 0.5,
        ),
        DockPosition::Bottom => Pos2::new(
            btn_screen.center().x - tip_size.x * 0.5,
            btn_screen.min.y - tip_size.y - gap,
        ),
        DockPosition::Top => Pos2::new(
            btn_screen.center().x - tip_size.x * 0.5,
            btn_screen.max.y + gap,
        ),
    };

    let builder = egui::ViewportBuilder::default()
        .with_title("StackDockTooltip")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_mouse_passthrough(true)
        .with_position(tip_pos)
        .with_resizable(false)
        .with_inner_size(tip_size)
        .with_visible(true);

    let bg = palette.flyout_bg;
    let border = palette.flyout_border;
    let text_color = palette.text_primary;

    ctx.show_viewport_immediate(tooltip_id, builder, move |ctx, _class| {
        // Применяем системное скругление Windows 11, чтобы не было чёрных уголков
        unsafe {
            let title = wide_literal("StackDockTooltip");
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !hwnd.is_invalid() {
                    let pref = windows::Win32::Graphics::Dwm::DWMWCP_ROUNDSMALL.0;
                    let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                        hwnd,
                        windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE,
                        &pref as *const _ as *const _,
                        std::mem::size_of::<i32>() as u32,
                    );
                }
            }
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let r = ui.max_rect();
                ui.painter().rect(
                    r,
                    CornerRadius::same(4),
                    bg,
                    Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );
                ui.painter()
                    .galley(Pos2::new(9.0, 5.0), galley.clone(), text_color);
            });
    });
}
/// Проверяет через Windows Shell API, есть ли сейчас файлы в Корзине
fn is_recycle_bin_full() -> bool {
    use windows::Win32::UI::Shell::{SHQueryRecycleBinW, SHQUERYRBINFO};
    unsafe {
        let mut info = SHQUERYRBINFO {
            cbSize: std::mem::size_of::<SHQUERYRBINFO>() as u32,
            ..Default::default()
        };
        if SHQueryRecycleBinW(PCWSTR::null(), &mut info).is_ok() {
            info.i64NumItems > 0
        } else {
            false
        }
    }
}

/// Очищает системную Корзину со стандартным диалогом подтверждения Windows
fn empty_system_recycle_bin() {
    use windows::Win32::UI::Shell::SHEmptyRecycleBinW;
    unsafe {
        let _ = SHEmptyRecycleBinW(None, PCWSTR::null(), 0);
    }
}

/// Загружает чёткую системную иконку пустой или полной Корзины Windows 11 (48x48)
fn load_stock_recycle_icon(ctx: &egui::Context, full: bool) -> Option<egui::TextureHandle> {
    use windows::Win32::Graphics::Gdi::{
        CreateCompatibleDC, CreateDIBSection, DeleteDC, DeleteObject, GetDIBits, SelectObject,
        BITMAPINFO, BITMAPINFOHEADER, BI_RGB, DIB_RGB_COLORS,
    };
    use windows::Win32::UI::Shell::{
        SHGetStockIconInfo, SHGSI_ICONLOCATION, SHSTOCKICONINFO, SIID_RECYCLER, SIID_RECYCLERFULL,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        DestroyIcon, DrawIconEx, PrivateExtractIconsW, DI_NORMAL, HICON,
    };

    unsafe {
        let siid = if full {
            SIID_RECYCLERFULL
        } else {
            SIID_RECYCLER
        };
        let mut sii = SHSTOCKICONINFO {
            cbSize: std::mem::size_of::<SHSTOCKICONINFO>() as u32,
            ..Default::default()
        };
        SHGetStockIconInfo(siid, SHGSI_ICONLOCATION, &mut sii).ok()?;

        let size = 48u32;
        let mut hicons = [HICON::default(); 1];
        let mut icon_id = 0u32;
        let extracted = PrivateExtractIconsW(
            &sii.szPath,
            sii.iIcon,
            size as i32,
            size as i32,
            Some(&mut hicons),
            Some(&mut icon_id),
            0,
        );
        let hicon = hicons[0];
        if extracted == 0 || hicon.is_invalid() {
            return None;
        }
        let hdc = CreateCompatibleDC(None);
        let mut bmi = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: size as i32,
                biHeight: -(size as i32),
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };

        let mut bits_ptr: *mut std::ffi::c_void = std::ptr::null_mut();
        let hbm = CreateDIBSection(hdc, &bmi, DIB_RGB_COLORS, &mut bits_ptr, None, 0).ok()?;

        let old_obj = SelectObject(hdc, hbm);
        let _ = DrawIconEx(
            hdc,
            0,
            0,
            hicon,
            size as i32,
            size as i32,
            0,
            None,
            DI_NORMAL,
        );

        let mut raw_bgra = vec![0u8; (size * size * 4) as usize];
        let _ = GetDIBits(
            hdc,
            hbm,
            0,
            size,
            Some(raw_bgra.as_mut_ptr() as *mut _),
            &mut bmi,
            DIB_RGB_COLORS,
        );

        SelectObject(hdc, old_obj);
        let _ = DeleteObject(hbm);
        let _ = DeleteDC(hdc);
        let _ = DestroyIcon(hicon);

        let mut rgba = Vec::with_capacity((size * size * 4) as usize);
        for chunk in raw_bgra.as_chunks::<4>().0 {
            rgba.push(chunk[2]);
            rgba.push(chunk[1]);
            rgba.push(chunk[0]);
            rgba.push(chunk[3]);
        }

        let color_image =
            egui::ColorImage::from_rgba_unmultiplied([size as usize, size as usize], &rgba);
        let name = if full {
            "stock_recycle_full"
        } else {
            "stock_recycle_empty"
        };
        Some(ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR))
    }
}
fn register_fluent_icons_font(ctx: &egui::Context) {
    let paths = [
        r"C:\Windows\Fonts\SegoeIcons.ttf",
        r"C:\Windows\Fonts\segmdl2.ttf",
    ];
    for path in paths {
        if let Ok(bytes) = std::fs::read(path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "fluent_icons".to_owned(),
                std::sync::Arc::new(egui::FontData::from_owned(bytes)),
            );
            fonts.families.insert(
                egui::FontFamily::Name("fluent".into()),
                vec!["fluent_icons".to_owned()],
            );
            ctx.set_fonts(fonts);
            break;
        }
    }
}

fn fluent_menu_item(ui: &mut egui::Ui, glyph: &str, label: &str, palette: &WinUiPalette) -> bool {
    let text_galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        palette.text_primary,
    );
    let desired_size = Vec2::new(
        (text_galley.size().x + 36.0).max(ui.available_width() - 5.0),
        28.0,
    );
    let (rect, resp) = ui.allocate_exact_size(desired_size, Sense::click());

    if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), palette.item_hover);
    }

    ui.painter().text(
        Pos2::new(rect.min.x + 14.0, rect.center().y),
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::new(14.0, egui::FontFamily::Name("fluent".into())),
        palette.text_primary,
    );

    ui.painter().galley(
        Pos2::new(
            rect.min.x + 28.0,
            rect.center().y - text_galley.size().y * 0.5,
        ),
        text_galley,
        palette.text_primary,
    );

    resp.clicked()
}
/// Отрисовывает иконку и (при включённой опции в горизонтальном Доке) подпись в одну строку с «…»
fn draw_dock_item_content(
    painter: &egui::Painter,
    btn_rect: Rect,
    tex: Option<&egui::TextureHandle>,
    label: &str,
    show_labels: bool,
    icon_scale: f32,
    text_color: Color32,
) {
    if show_labels {
        let icon_center = Pos2::new(btn_rect.center().x, btn_rect.min.y + 20.0);
        let icon_rect = Rect::from_center_size(icon_center, Vec2::splat(30.0 * icon_scale));
        if let Some(t) = tex {
            painter.image(
                t.id(),
                icon_rect,
                Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        let max_w = btn_rect.width() - 6.0;
        let mut job = egui::text::LayoutJob::simple(
            label.to_owned(),
            egui::FontId::proportional(11.0),
            text_color,
            max_w,
        );
        job.halign = egui::Align::Center;
        job.wrap = egui::text::TextWrapping {
            max_width: max_w,
            max_rows: 1,
            break_anywhere: true,
            overflow_character: Some('…'),
        };

        let galley = painter.layout_job(job);
        painter.galley(
            Pos2::new(btn_rect.center().x, btn_rect.max.y - 18.0),
            galley,
            text_color,
        );
    } else if let Some(t) = tex {
        let inset = 6.0 + (1.0 - icon_scale) * 14.0;
        let icon_rect = btn_rect.shrink(inset);
        painter.image(
            t.id(),
            icon_rect,
            Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
            Color32::WHITE,
        );
    }
}
fn render_dock_context_menu(
    ctx: &egui::Context,
    menu_state: &mut Option<DockContextMenuState>,
    config: &mut AppConfig,
    palette: &WinUiPalette,
    t: &crate::i18n::Strings,
) {
    let menu_id = egui::ViewportId::from_hash_of("dock_external_ctx_menu");
    let Some(state) = *menu_state else {
        return;
    };

    let (label1, label2) = match state.kind {
        DockMenuKind::RecycleBin => (t.open_recycle_bin, t.empty_recycle_bin),
        DockMenuKind::DockBackground => (t.configure_stacks, t.restore_desktop_icons),
    };

    let max_text_w = ctx.fonts(|f| {
        let font = egui::FontId::proportional(13.0);
        let w1 = f
            .layout_no_wrap(label1.to_owned(), font.clone(), palette.text_primary)
            .size()
            .x;
        let w2 = f
            .layout_no_wrap(label2.to_owned(), font, palette.text_primary)
            .size()
            .x;
        w1.max(w2)
    });

    // 28px слева (под глиф) + ширина текста + 14px справа + 10px внешние отступы рамки
    let menu_w = (max_text_w + 52.0).max(165.0);
    let menu_size = Vec2::new(menu_w, 68.0);

    // Открываем чуть выше курсора, если Док снизу, чтобы меню было полностью видно
    let pos = Pos2::new(
        state.screen_pos.x,
        (state.screen_pos.y - menu_size.y - 6.0).max(8.0),
    );

    let builder = egui::ViewportBuilder::default()
        .with_title("StackDockContextMenu")
        .with_decorations(false)
        .with_transparent(true)
        .with_always_on_top()
        .with_taskbar(false)
        .with_position(pos)
        .with_resizable(false)
        .with_inner_size(menu_size)
        .with_visible(true);

    let bg = palette.flyout_bg;
    let border = palette.flyout_border;
    let mut close_menu = false;
    let mut close_dock = false;
    let mut open_settings_flag = false;

    ctx.show_viewport_immediate(menu_id, builder, |ctx, _class| {
        unsafe {
            let title = wide_literal("StackDockContextMenu");
            if let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) {
                if !hwnd.is_invalid() {
                    let pref = windows::Win32::Graphics::Dwm::DWMWCP_ROUNDSMALL.0;
                    let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(
                        hwnd,
                        windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE,
                        &pref as *const _ as *const _,
                        std::mem::size_of::<i32>() as u32,
                    );
                }
            }
        }
        // Закрытие по Esc или при клике мимо меню (потеря фокуса после 150 мс)
        let lost_focus = state.opened_at.elapsed().as_millis() > 150
            && !ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) || lost_focus {
            close_menu = true;
            return;
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let r = ui.max_rect().shrink(0.5);
                ui.painter().rect(
                    r,
                    CornerRadius::same(4),
                    bg,
                    Stroke::new(1.0, border),
                    egui::StrokeKind::Inside,
                );

                ui.add_space(5.0);
                ui.horizontal(|ui| {
                    ui.add_space(5.0);
                    ui.vertical(|ui| match state.kind {
                        DockMenuKind::RecycleBin => {
                            if fluent_menu_item(ui, "\u{EC50}", t.open_recycle_bin, palette) {
                                let _ = Command::new("explorer.exe")
                                    .arg("shell:RecycleBinFolder")
                                    .spawn();
                                close_menu = true;
                            }
                            if fluent_menu_item(ui, "\u{E74D}", t.empty_recycle_bin, palette) {
                                empty_system_recycle_bin();
                                close_menu = true;
                            }
                        }
                        DockMenuKind::DockBackground => {
                            if fluent_menu_item(ui, "\u{E713}", t.configure_stacks, palette) {
                                open_settings_flag = true;
                                close_menu = true;
                            }
                            if fluent_menu_item(ui, "\u{E7F4}", t.restore_desktop_icons, palette) {
                                let _ = restore_stacks_to_desktop(config);
                                close_menu = true;
                                close_dock = true;
                            }
                        }
                    });
                });
            });
    });

    if close_menu {
        *menu_state = None;
        ctx.send_viewport_cmd_to(menu_id, egui::ViewportCommand::Close);
    }
    if open_settings_flag {
        unsafe {
            let title = wide_literal(t.window_title);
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

    if close_dock {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
    }
}
