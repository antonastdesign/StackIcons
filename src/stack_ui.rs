use crate::config::{AppConfig, DisplayMode, StackProfile};
use crate::i18n::{resolve_lang, tr};
use crate::icons::IconCache;
use crate::layout::{
    calculate_fan_layout, calculate_grid_layout, get_cursor_and_work_area, resolve_effective_mode,
    FanLayout, GridLayout,
};
use crate::scanner::{scan_directory, StackItem};
use crate::shortcut::launch_item;
use crate::theme_winui::{apply_theme_preference, WinUiPalette};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::process::Command;
use std::time::Instant;

#[derive(Clone)]
enum ActiveLayout {
    Grid(GridLayout),
    Fan(FanLayout),
}

pub struct StackFlyoutApp {
    _config: AppConfig,
    profile: StackProfile,
    all_items: Vec<StackItem>,
    filtered_items: Vec<StackItem>,
    search_query: String,
    icon_cache: IconCache,
    layout: Option<ActiveLayout>,
    start_time: Instant,
    has_gained_focus: bool,
    shell_menu_open: bool,
}

impl StackFlyoutApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig, profile: StackProfile) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        let items = scan_directory(&profile.target_folder);
        Self {
            _config: config,
            profile,
            filtered_items: items.clone(),
            all_items: items,
            search_query: String::new(),
            icon_cache: IconCache::default(),
            layout: None,
            start_time: Instant::now(),
            has_gained_focus: false,
            shell_menu_open: false,
        }
    }

    fn update_filter(&mut self) {
        if self.search_query.is_empty() {
            self.filtered_items = self.all_items.clone();
        } else {
            let q = self.search_query.to_lowercase();
            self.filtered_items = self
                .all_items
                .iter()
                .filter(|item| item.name.to_lowercase().contains(&q))
                .cloned()
                .collect();
        }
    }

    fn open_settings(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).spawn();
        }
    }
}

impl eframe::App for StackFlyoutApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0_f32; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        // Инициализация геометрии окна при первом кадре с учётом точного DPI
        let mut interactive_rects: Vec<egui::Rect> = Vec::new();
        if self.layout.is_none() {
            let ppp = ctx.pixels_per_point();
            let (cursor, work_area) = get_cursor_and_work_area(ppp);
            let mode = resolve_effective_mode(&self.profile, self.all_items.len());

            let active = match mode {
                DisplayMode::Fan => {
                    let fan = calculate_fan_layout(cursor, work_area, self.all_items.len());
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(fan.window_pos));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(fan.window_size));

                    ActiveLayout::Fan(fan)
                }
                _ => {
                    let grid = calculate_grid_layout(
                        cursor,
                        work_area,
                        self.all_items.len(),
                        self.profile.grid_columns,
                        self._config.show_stack_title_in_grid,
                    );
                    ctx.send_viewport_cmd(egui::ViewportCommand::OuterPosition(grid.window_pos));
                    ctx.send_viewport_cmd(egui::ViewportCommand::InnerSize(grid.window_size));
                    ActiveLayout::Grid(grid)
                }
            };
            self.layout = Some(active);
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }

        // Закрытие по Esc или при потере фокуса (клик мимо стека)
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused {
            self.has_gained_focus = true;
        } else if self.has_gained_focus && !self.shell_menu_open {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Быстрая фильтрация при вводе текста с клавиатуры
        let mut filter_dirty = false;
        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Text(txt) = ev {
                    self.search_query.push_str(txt);
                    filter_dirty = true;
                }
            }
            if i.key_pressed(egui::Key::Backspace) && !self.search_query.is_empty() {
                self.search_query.pop();
                filter_dirty = true;
            }
        });
        if filter_dirty {
            self.update_filter();
        }

        let is_dark = ctx.style().visuals.dark_mode;
        let palette = WinUiPalette::from_dark_mode(is_dark);
        let t = tr(resolve_lang(self._config.language));

        let elapsed = self.start_time.elapsed().as_secs_f32();
        let anim_t = (elapsed / 0.18).min(1.0);
        let ease_out = 1.0 - (1.0 - anim_t).powi(3);
        if anim_t < 1.0 {
            ctx.request_repaint();
        }

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                // Контекстное меню по правому клику
                let bg_resp =
                    ui.interact(ui.max_rect(), ui.id().with("stack_bg_ctx"), Sense::click());
                bg_resp.context_menu(|ui| {
                    if ui.button(t.configure_stacks).clicked() {
                        self.open_settings();
                        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    }
                });

                let Some(layout) = self.layout.clone() else {
                    return;
                };

                match layout {
                    ActiveLayout::Grid(grid) => {
                        self.render_grid(ui, ctx, &grid, &palette, ease_out);
                        ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(false));
                    }
                    ActiveLayout::Fan(fan) => {
                        self.render_fan(ui, ctx, &fan, &palette, ease_out, &mut interactive_rects);
                        if !self.shell_menu_open {
                            update_passthrough_by_cursor(ctx, fan.window_pos, &interactive_rects);
                        }
                        ctx.request_repaint_after(std::time::Duration::from_millis(16));
                    }
                }
            });
    }
}

impl StackFlyoutApp {
    fn render_grid(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        grid: &GridLayout,
        palette: &WinUiPalette,
        ease: f32,
    ) {
        let t = tr(resolve_lang(self._config.language));
        // Плавное появление снизу вверх
        let y_offset = (1.0 - ease) * 14.0;
        let rect = grid.panel_rect.translate(Vec2::new(0.0, y_offset));

        // Отрисовка скруглённой карточки WinUI 3 Flyout (без «хвостика»)
        ui.painter().rect(
            rect,
            CornerRadius::same(12),
            palette.flyout_bg,
            Stroke::new(1.0, palette.flyout_border),
            egui::StrokeKind::Inside,
        );
        let inner_rect = rect.shrink(grid.padding);
        let mut child_ui = ui.new_child(egui::UiBuilder::new().max_rect(inner_rect));

        if self._config.show_stack_title_in_grid {
            child_ui.add_space(2.0);
            child_ui.vertical_centered(|ui| {
                ui.label(
                    egui::RichText::new(&self.profile.name)
                        .size(16.5)
                        .strong()
                        .color(palette.text_primary),
                );
            });
            child_ui.add_space(14.0);
        }

        if !self.search_query.is_empty() {
            child_ui.label(
                egui::RichText::new(format!("{} {}", t.search_prefix, self.search_query))
                    .size(12.0)
                    .color(palette.accent),
            );
            child_ui.add_space(4.0);
        }

        if self.filtered_items.is_empty() {
            child_ui.centered_and_justified(|ui| {
                ui.label(
                    egui::RichText::new(t.folder_empty)
                        .size(13.0)
                        .color(palette.text_secondary),
                );
            });
            return;
        }

        let items_snapshot = self.filtered_items.clone();
        let cols = grid.columns;
        let cell_size = grid.cell_size;

        egui::ScrollArea::vertical()
            .max_height(inner_rect.height())
            .max_height(child_ui.available_height())
            .show(&mut child_ui, |ui| {
                for row_items in items_snapshot.chunks(cols) {
                    ui.horizontal(|ui| {
                        for item in row_items {
                            let (cell_rect, resp) =
                                ui.allocate_exact_size(cell_size, Sense::click());

                            if resp.hovered() {
                                ui.painter().rect(
                                    cell_rect,
                                    CornerRadius::same(8),
                                    palette.item_hover,
                                    Stroke::new(1.0, palette.card_border),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            // Иконка 48x48 по центру сверху
                            let icon_center =
                                Pos2::new(cell_rect.center().x, cell_rect.min.y + 30.0);
                            let icon_size = if resp.hovered() { 51.0 } else { 48.0 };
                            let icon_rect =
                                Rect::from_center_size(icon_center, Vec2::splat(icon_size));

                            if let Some(tex) =
                                self.icon_cache.get_or_load_file_icon(ctx, &item.path)
                            {
                                ui.painter().image(
                                    tex.id(),
                                    icon_rect,
                                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                                    Color32::WHITE,
                                );
                            }

                            // Подпись под иконкой строго в 2 строки с многоточием (…)
                            let text_rect = Rect::from_min_max(
                                Pos2::new(cell_rect.min.x + 4.0, cell_rect.min.y + 56.0),
                                Pos2::new(cell_rect.max.x - 4.0, cell_rect.max.y - 3.0),
                            );

                            let mut job = egui::text::LayoutJob::simple(
                                item.name.clone(),
                                egui::FontId::proportional(11.5),
                                palette.text_primary,
                                text_rect.width(),
                            );
                            job.halign = egui::Align::Center;
                            job.wrap = egui::text::TextWrapping {
                                max_width: text_rect.width(),
                                max_rows: 2,
                                break_anywhere: true,
                                overflow_character: Some('…'),
                            };

                            let galley = ui.painter().layout_job(job);
                            ui.painter().galley(
                                Pos2::new(text_rect.center().x, text_rect.min.y),
                                galley,
                                palette.text_primary,
                            );

                            if resp.clicked() {
                                launch_item(&item.path);
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            } else if resp.secondary_clicked() {
                                let executed = show_windows_shell_context_menu(&item.path);
                                self.shell_menu_open = false;
                                if executed {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                                } else {
                                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                                }
                            }
                            resp.on_hover_text(&item.name);
                        }
                    });
                    ui.add_space(4.0);
                }
            });
    }
    fn render_fan(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        fan: &FanLayout,
        palette: &WinUiPalette,
        ease: f32,
        interactive_rects: &mut Vec<Rect>,
    ) {
        let items_snapshot = self.filtered_items.clone();
        for (i, item) in items_snapshot.iter().enumerate() {
            let Some(&target_pos) = fan.item_targets.get(i) else {
                break;
            };
            let current_pos = Pos2::new(
                egui::lerp(fan.origin_local.x..=target_pos.x, ease),
                egui::lerp(fan.origin_local.y..=target_pos.y, ease),
            );
            let icon_rect = Rect::from_center_size(current_pos, Vec2::splat(48.0));
            let resp = ui.allocate_rect(icon_rect, Sense::click());
            let hovered = resp.hovered();
            let draw_icon_rect = if hovered {
                Rect::from_center_size(current_pos, Vec2::splat(54.0))
            } else {
                icon_rect
            };
            if let Some(tex) = self.icon_cache.get_or_load_file_icon(ctx, &item.path) {
                ui.painter().image(
                    tex.id(),
                    draw_icon_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            }
            // Подпись в компактной скруглённой плашке WinUI 3
            let galley = ui.painter().layout_no_wrap(
                item.name.clone(),
                egui::FontId::proportional(12.5),
                palette.text_primary,
            );
            let pill_size = galley.size() + Vec2::new(16.0, 8.0);
            let pill_center_x = if fan.bend_left {
                current_pos.x - 32.0 - pill_size.x * 0.5
            } else {
                current_pos.x + 32.0 + pill_size.x * 0.5
            };
            let pill_rect =
                Rect::from_center_size(Pos2::new(pill_center_x, current_pos.y), pill_size);
            interactive_rects.push(icon_rect);
            interactive_rects.push(pill_rect);

            let pill_resp = ui.allocate_rect(pill_rect, Sense::click());
            let is_active = hovered || pill_resp.hovered();
            let border = if is_active {
                Stroke::new(1.2, palette.accent)
            } else {
                Stroke::new(1.0, palette.flyout_border)
            };
            ui.painter().rect(
                pill_rect,
                CornerRadius::same(6),
                palette.flyout_bg,
                border,
                egui::StrokeKind::Inside,
            );
            ui.painter().galley(
                pill_rect.min + Vec2::new(8.0, 4.0),
                galley,
                palette.text_primary,
            );
            if resp.clicked() || pill_resp.clicked() {
                launch_item(&item.path);
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            } else if resp.secondary_clicked() || pill_resp.secondary_clicked() {
                self.shell_menu_open = true;
                let executed = show_windows_shell_context_menu(&item.path);
                self.shell_menu_open = false;
                if executed {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                } else {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
                }
            }
        }
    }
}
fn update_passthrough_by_cursor(
    ctx: &egui::Context,
    window_pos: egui::Pos2,
    interactive_rects: &[egui::Rect],
) {
    use windows::Win32::Foundation::POINT;
    use windows::Win32::UI::WindowsAndMessaging::GetCursorPos;

    let ppp = ctx.pixels_per_point();
    let over_item = unsafe {
        let mut pt = POINT::default();
        if GetCursorPos(&mut pt).is_ok() {
            let cursor_logical = egui::pos2(pt.x as f32 / ppp, pt.y as f32 / ppp);
            let local_pos = egui::pos2(
                cursor_logical.x - window_pos.x,
                cursor_logical.y - window_pos.y,
            );
            interactive_rects
                .iter()
                .any(|r| r.expand(6.0).contains(local_pos))
        } else {
            true
        }
    };

    ctx.send_viewport_cmd(egui::ViewportCommand::MousePassthrough(!over_item));
}
/// Открывает нативное системное контекстное меню Windows (IContextMenu) для файла или ярлыка
fn show_windows_shell_context_menu(path: &std::path::Path) -> bool {
    use std::os::windows::ffi::OsStrExt;
    use windows::core::{PCSTR, PCWSTR};
    use windows::Win32::Foundation::{HWND, POINT};
    use windows::Win32::System::Com::{
        CoInitializeEx, CoTaskMemFree, CoUninitialize, COINIT_APARTMENTTHREADED,
    };
    use windows::Win32::UI::Shell::{
        IContextMenu, IShellFolder, SHBindToParent, SHParseDisplayName, CMF_NORMAL,
        CMINVOKECOMMANDINFO,
    };
    use windows::Win32::UI::WindowsAndMessaging::{
        CreatePopupMenu, DestroyMenu, GetCursorPos, SetForegroundWindow, TrackPopupMenuEx,
        TPM_LEFTALIGN, TPM_RETURNCMD, TPM_RIGHTBUTTON,
    };

    let wide_path: Vec<u16> = path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    unsafe {
        let co_init = CoInitializeEx(None, COINIT_APARTMENTTHREADED).is_ok();
        let mut result = false;

        let mut pidl = std::ptr::null_mut();
        if SHParseDisplayName(PCWSTR(wide_path.as_ptr()), None, &mut pidl, 0, None).is_ok()
            && !pidl.is_null()
        {
            let mut child_pidl = std::ptr::null_mut();
            if let Ok(folder) = SHBindToParent::<IShellFolder>(pidl, Some(&mut child_pidl)) {
                let child_slice = [child_pidl as *const _];
                if let Ok(ctx_menu) =
                    folder.GetUIObjectOf::<HWND, IContextMenu>(HWND::default(), &child_slice, None)
                {
                    if let Ok(hmenu) = CreatePopupMenu() {
                        if ctx_menu
                            .QueryContextMenu(hmenu, 0, 1, 0x7FFF, CMF_NORMAL)
                            .is_ok()
                        {
                            let mut pt = POINT::default();
                            let _ = GetCursorPos(&mut pt);

                            // Находим окно StackFlyout и выводим его на передний план, чтобы TrackPopupMenuEx закрывался при клике мимо
                            let title: Vec<u16> = "StackFlyout\0".encode_utf16().collect();
                            let hwnd = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
                                PCWSTR::null(),
                                PCWSTR(title.as_ptr()),
                            )
                            .unwrap_or(HWND::default());
                            if !hwnd.is_invalid() {
                                let _ = SetForegroundWindow(hwnd);
                            }

                            let cmd = TrackPopupMenuEx(
                                hmenu,
                                (TPM_LEFTALIGN | TPM_RIGHTBUTTON | TPM_RETURNCMD).0,
                                pt.x,
                                pt.y,
                                hwnd,
                                None,
                            );

                            if cmd.0 > 0 {
                                let info = CMINVOKECOMMANDINFO {
                                    cbSize: std::mem::size_of::<CMINVOKECOMMANDINFO>() as u32,
                                    hwnd,
                                    lpVerb: PCSTR((cmd.0 - 1) as usize as *const u8),
                                    nShow: 1, // SW_SHOWNORMAL
                                    ..Default::default()
                                };
                                if ctx_menu.InvokeCommand(&info).is_ok() {
                                    result = true;
                                }
                            }
                        }
                        let _ = DestroyMenu(hmenu);
                    }
                }
            }
            CoTaskMemFree(Some(pidl as *const _));
        }

        if co_init {
            CoUninitialize();
        }
        result
    }
}
