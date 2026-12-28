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
    selected_index: Option<usize>,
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
            selected_index: None,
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
            self.selected_index = None;
        } else {
            let q = self.search_query.to_lowercase();
            self.filtered_items = self
                .all_items
                .iter()
                .filter(|item| item.name.to_lowercase().contains(&q))
                .cloned()
                .collect();
            self.selected_index = if self.filtered_items.is_empty() {
                None
            } else {
                Some(0)
            };
        }
    }

    fn move_selection(&mut self, key: egui::Key) {
        let len = self.filtered_items.len();
        if len == 0 {
            self.selected_index = None;
            return;
        }

        let cols = match &self.layout {
            Some(ActiveLayout::Grid(grid)) => grid.columns.max(1),
            _ => 1,
        };

        let Some(cur) = self.selected_index else {
            self.selected_index = Some(0);
            return;
        };

        let next = match &self.layout {
            Some(ActiveLayout::Grid(_)) => match key {
                egui::Key::ArrowRight => (cur + 1) % len,
                egui::Key::ArrowLeft => (cur + len - 1) % len,
                egui::Key::ArrowDown => {
                    if cur + cols < len {
                        cur + cols
                    } else {
                        cur % cols
                    }
                }
                egui::Key::ArrowUp => {
                    if cur >= cols {
                        cur - cols
                    } else {
                        let col = cur % cols;
                        let last_row_start = ((len - 1) / cols) * cols;
                        (last_row_start + col).min(len - 1)
                    }
                }
                _ => cur,
            },
            _ => match key {
                egui::Key::ArrowDown | egui::Key::ArrowRight => (cur + 1) % len,
                egui::Key::ArrowUp | egui::Key::ArrowLeft => (cur + len - 1) % len,
                _ => cur,
            },
        };

        self.selected_index = Some(next);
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

        // Закрытие по Esc (или сброс активного поиска при первом нажатии Esc)
        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if !self.search_query.is_empty() {
                self.search_query.clear();
                self.update_filter();
            } else {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }
        }

        let focused = ctx.input(|i| i.viewport().focused.unwrap_or(true));
        if focused {
            self.has_gained_focus = true;
        } else if self.has_gained_focus
            && !self.shell_menu_open
            && self.start_time.elapsed().as_millis() > 350
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return;
        }

        // Обработка клавиатуры: ввод поиска, навигация стрелками и запуск по Enter
        let mut filter_dirty = false;
        let mut nav_key: Option<egui::Key> = None;
        let mut enter_pressed = false;

        ctx.input(|i| {
            for ev in &i.events {
                if let egui::Event::Text(txt) = ev {
                    let filtered_chars: String = txt.chars().filter(|c| !c.is_control()).collect();
                    if !filtered_chars.is_empty() {
                        self.search_query.push_str(&filtered_chars);
                        filter_dirty = true;
                    }
                }
            }
            if i.key_pressed(egui::Key::Backspace) && !self.search_query.is_empty() {
                self.search_query.pop();
                filter_dirty = true;
            }
            for key in [
                egui::Key::ArrowUp,
                egui::Key::ArrowDown,
                egui::Key::ArrowLeft,
                egui::Key::ArrowRight,
            ] {
                if i.key_pressed(key) {
                    nav_key = Some(key);
                }
            }
            if i.key_pressed(egui::Key::Enter) {
                enter_pressed = true;
            }
        });

        if filter_dirty {
            self.update_filter();
            ctx.send_viewport_cmd(egui::ViewportCommand::Focus);
        }
        if let Some(key) = nav_key {
            self.move_selection(key);
        }
        if enter_pressed && !self.shell_menu_open {
            let launch_idx = self.selected_index.or({
                if !self.filtered_items.is_empty() {
                    Some(0)
                } else {
                    None
                }
            });
            if let Some(idx) = launch_idx {
                if let Some(item) = self.filtered_items.get(idx) {
                    launch_item(&item.path);
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                    return;
                }
            }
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
    /// Отрисовывает компактное поле поиска в стиле WinUI 3 TextBox
    fn draw_winui_search_box(
        &mut self,
        ui: &mut egui::Ui,
        palette: &WinUiPalette,
        prefix_label: &str,
        width: f32,
    ) -> Rect {
        let is_dark = ui.style().visuals.dark_mode;
        let box_height = 30.0;
        let w = width.max(80.0);
        let (box_rect, resp) = ui.allocate_exact_size(Vec2::new(w, box_height), Sense::click());

        let input_bg = if is_dark {
            Color32::from_rgba_unmultiplied(45, 45, 48, 235)
        } else {
            Color32::from_rgba_unmultiplied(255, 255, 255, 240)
        };
        let border_color = if is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 28)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 26)
        };

        ui.painter().rect(
            box_rect,
            CornerRadius::same(6),
            input_bg,
            Stroke::new(1.0, border_color),
            egui::StrokeKind::Inside,
        );

        // Акцентная нижняя полоска фокуса WinUI 3 (2 px)
        let accent_bar = Rect::from_min_max(
            Pos2::new(box_rect.min.x + 2.0, box_rect.max.y - 2.0),
            Pos2::new(box_rect.max.x - 2.0, box_rect.max.y),
        );
        ui.painter()
            .rect_filled(accent_bar, CornerRadius::same(2), palette.accent);

        // Векторная иконка лупы WinUI 3
        let lens_center = Pos2::new(box_rect.min.x + 14.5, box_rect.center().y - 1.0);
        let lens_radius = 4.2;
        ui.painter().circle_stroke(
            lens_center,
            lens_radius,
            Stroke::new(1.3, palette.text_secondary),
        );
        ui.painter().line_segment(
            [
                Pos2::new(lens_center.x + 3.0, lens_center.y + 3.0),
                Pos2::new(lens_center.x + 6.2, lens_center.y + 6.2),
            ],
            Stroke::new(1.4, palette.text_secondary),
        );

        // Текст «Поиск: запрос» (без сложного LayoutJob)
        let display_text = format!("{} {}", prefix_label, self.search_query);
        let text_galley = ui.painter().layout_no_wrap(
            display_text,
            egui::FontId::proportional(12.5),
            palette.text_primary,
        );
        let text_clip = Rect::from_min_max(
            Pos2::new(box_rect.min.x + 30.0, box_rect.min.y),
            Pos2::new(
                (box_rect.max.x - 28.0).max(box_rect.min.x + 34.0),
                box_rect.max.y,
            ),
        );
        ui.painter().with_clip_rect(text_clip).galley(
            Pos2::new(
                box_rect.min.x + 30.0,
                box_rect.center().y - text_galley.size().y * 0.5,
            ),
            text_galley,
            palette.text_primary,
        );

        // Кнопка очистки «×» справа внутри поля
        let clear_rect = Rect::from_center_size(
            Pos2::new(box_rect.max.x - 15.0, box_rect.center().y),
            Vec2::splat(20.0),
        );
        let pointer_in_clear = resp
            .hover_pos()
            .map(|p| clear_rect.contains(p))
            .unwrap_or(false);
        if pointer_in_clear {
            ui.painter()
                .rect_filled(clear_rect, CornerRadius::same(4), palette.item_hover);
        }
        // Векторный крестик очистки «×»
        let cx = clear_rect.center().x;
        let cy = clear_rect.center().y;
        let d = 3.5;
        let cross_stroke = Stroke::new(1.3, palette.text_secondary);
        ui.painter().line_segment(
            [Pos2::new(cx - d, cy - d), Pos2::new(cx + d, cy + d)],
            cross_stroke,
        );
        ui.painter().line_segment(
            [Pos2::new(cx + d, cy - d), Pos2::new(cx - d, cy + d)],
            cross_stroke,
        );

        if resp.clicked() && pointer_in_clear {
            self.search_query.clear();
            self.update_filter();
        }

        box_rect
    }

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
            let search_w = child_ui.available_width();
            self.draw_winui_search_box(&mut child_ui, palette, t.search_prefix, search_w);
            child_ui.add_space(8.0);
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
        let mouse_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.1);

        egui::ScrollArea::vertical()
            .max_height(child_ui.available_height())
            .show(&mut child_ui, |ui| {
                for (row_idx, row_items) in items_snapshot.chunks(cols).enumerate() {
                    ui.horizontal(|ui| {
                        for (col_idx, item) in row_items.iter().enumerate() {
                            let item_idx = row_idx * cols + col_idx;
                            let (cell_rect, resp) =
                                ui.allocate_exact_size(cell_size, Sense::click());

                            if resp.hovered() && mouse_moved {
                                self.selected_index = Some(item_idx);
                            }

                            let is_selected = self.selected_index == Some(item_idx);
                            if is_selected {
                                ui.scroll_to_rect(cell_rect, None);
                            }

                            if resp.hovered() || is_selected {
                                let border = if is_selected && !resp.hovered() {
                                    Stroke::new(1.2, palette.accent)
                                } else {
                                    Stroke::new(1.0, palette.card_border)
                                };
                                ui.painter().rect(
                                    cell_rect,
                                    CornerRadius::same(8),
                                    palette.item_hover,
                                    border,
                                    egui::StrokeKind::Inside,
                                );
                            }

                            // Иконка 48x48 по центру сверху
                            let icon_center =
                                Pos2::new(cell_rect.center().x, cell_rect.min.y + 30.0);
                            let icon_size = if resp.hovered() || is_selected {
                                51.0
                            } else {
                                48.0
                            };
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
        let mouse_moved = ctx.input(|i| i.pointer.delta().length_sq() > 0.1);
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
            let pointer_active = hovered || pill_resp.hovered();
            if pointer_active && mouse_moved {
                self.selected_index = Some(i);
            }
            let is_selected = self.selected_index == Some(i);
            let is_active = pointer_active || is_selected;

            let draw_icon_rect = if is_active {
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

            let border = if is_active {
                Stroke::new(1.4, palette.accent)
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
                            .unwrap_or_default();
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
