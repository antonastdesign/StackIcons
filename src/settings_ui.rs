use crate::autostart::{ensure_user_icons_dir, is_dock_autostart_enabled, set_dock_autostart};
use crate::config::{
    AppConfig, AppLanguage, DisplayMode, DockPosition, StackOpenTrigger, StackProfile, ThemeSetting,
};
use crate::desktop_icons::{
    move_stacks_to_dock, restore_stacks_to_desktop, set_desktop_recycle_bin_hidden,
};
use crate::i18n::{resolve_lang, tr, Strings};
use crate::icons::IconCache;
use crate::shortcut::{
    create_or_update_shortcut, remove_outdated_stack_shortcuts, shortcut_path_in_backup,
    shortcut_path_in_dock_storage, shortcut_path_on_desktop,
};
use crate::theme_winui::{
    apply_theme_preference, apply_winui_backdrop, BackdropMaterial, WinUiPalette,
};
use crate::updater::{check_for_updates, format_last_check, now_unix_secs, UpdateCheckOutcome};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use std::process::Command;
use std::sync::mpsc::{self, Receiver};
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, FindWindowW, IsZoomed, LookupIconIdFromDirectoryEx, SendMessageW,
    SetWindowPos, ShowWindow, ICON_BIG, ICON_SMALL, LR_DEFAULTCOLOR, SWP_FRAMECHANGED,
    SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER, SW_MAXIMIZE, SW_RESTORE, WM_SETICON,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum NavSection {
    Stack(usize),
    Settings,
}

pub struct SettingsApp {
    config: AppConfig,
    active_nav: NavSection,
    icon_cache: IconCache,
    status_message: Option<(String, bool)>,
    last_dark_state: Option<bool>,
    dock_autostart: bool,
    about_expanded: bool,
    taskbar_icon_applied: bool,
    dragging_stack: Option<usize>,
    update_checking: bool,
    update_outcome: Option<UpdateCheckOutcome>,
    update_rx: Option<Receiver<UpdateCheckOutcome>>,
    backup_status: Option<String>,
}

impl SettingsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        register_fluent_icons_font(&cc.egui_ctx);
        let active_nav = NavSection::Stack(0);
        Self {
            config,
            active_nav,
            icon_cache: IconCache::default(),
            status_message: None,
            last_dark_state: None,
            dock_autostart: is_dock_autostart_enabled(),
            about_expanded: false,
            taskbar_icon_applied: false,
            dragging_stack: None,
            update_checking: false,
            update_outcome: None,
            update_rx: None,
            backup_status: None,
        }
    }

    fn sync_stack_shortcut(&self, profile: &StackProfile) -> anyhow::Result<()> {
        remove_outdated_stack_shortcuts(profile);

        // Всегда сохраняем актуальную резервную копию ярлыка в папку Desktop Backup
        let backup_path = shortcut_path_in_backup(profile);
        let _ = create_or_update_shortcut(profile, &backup_path);

        if self.config.dock_mode {
            let path = shortcut_path_in_dock_storage(profile);
            create_or_update_shortcut(profile, &path)
        } else {
            let path = shortcut_path_on_desktop(profile)?;
            create_or_update_shortcut(profile, &path)
        }
    }

    fn save_quietly(&mut self) {
        if let Err(e) = self.config.save() {
            self.status_message = Some((format!("Ошибка сохранения: {}", e), true));
        }
    }

    fn launch_dock_process(&self) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).arg("--dock").spawn();
        }
    }

    fn launch_test_stack(&self, stack_id: &str) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).args(["--stack", stack_id]).spawn();
        }
    }
}

impl eframe::App for SettingsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0_f32; 4]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        if ctx.input(|i| i.viewport().close_requested()) {
            std::process::exit(0);
        }

        handle_frameless_window_resize(ctx);

        if !self.taskbar_icon_applied && apply_exe_icon_to_taskbar() {
            self.taskbar_icon_applied = true;
        }

        if let Some(rx) = &self.update_rx {
            if let Ok(outcome) = rx.try_recv() {
                self.update_checking = false;
                self.update_rx = None;
                self.config.last_update_check_ts = Some(now_unix_secs());
                self.save_quietly();
                self.update_outcome = Some(outcome);
            } else {
                ctx.request_repaint_after(std::time::Duration::from_millis(100));
            }
        }

        let is_dark = ctx.style().visuals.dark_mode;
        if self.last_dark_state != Some(is_dark) {
            let is_first_init = self.last_dark_state.is_none();
            self.last_dark_state = Some(is_dark);
            crate::theme_winui::apply_winui_visuals(ctx);
            if let Some(hwnd) = get_settings_hwnd() {
                unsafe {
                    let h = windows::Win32::Foundation::HWND(hwnd as *mut _);
                    if is_first_init {
                        let _ =
                            ShowWindow(h, windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL);
                        let ppp = ctx.pixels_per_point();
                        let w = (900.0 * ppp) as i32;
                        let h_px = (660.0 * ppp) as i32;
                        let _ = SetWindowPos(
                            h,
                            None,
                            180,
                            100,
                            w,
                            h_px,
                            SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                        );
                    } else {
                        let _ = SetWindowPos(
                            h,
                            None,
                            0,
                            0,
                            0,
                            0,
                            SWP_NOMOVE
                                | SWP_NOSIZE
                                | SWP_NOZORDER
                                | SWP_NOACTIVATE
                                | SWP_FRAMECHANGED,
                        );
                    }
                }
                apply_winui_backdrop(hwnd, is_dark, BackdropMaterial::Mica);
                ctx.request_repaint();
            }
        }

        let palette = WinUiPalette::from_dark_mode(is_dark);
        let t = tr(resolve_lang(self.config.language));
        let exe_path = std::env::current_exe().unwrap_or_default();

        // Бесшовная верхняя шапка окна в стиле WinUI 3
        egui::TopBottomPanel::top("winui_titlebar")
            .exact_height(36.0)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(palette.nav_bg)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin {
                        left: 14,
                        right: 0,
                        top: 0,
                        bottom: 0,
                    }),
            )
            .show(ctx, |ui| {
                let titlebar_rect = ui.max_rect();

                let btn_w = 46.0;
                let btn_h = titlebar_rect.height();
                let close_rect = egui::Rect::from_min_size(
                    egui::pos2(titlebar_rect.max.x - btn_w, titlebar_rect.min.y),
                    Vec2::new(btn_w, btn_h),
                );
                let max_rect = egui::Rect::from_min_size(
                    egui::pos2(titlebar_rect.max.x - btn_w * 2.0, titlebar_rect.min.y),
                    Vec2::new(btn_w, btn_h),
                );
                let min_rect = egui::Rect::from_min_size(
                    egui::pos2(titlebar_rect.max.x - btn_w * 3.0, titlebar_rect.min.y),
                    Vec2::new(btn_w, btn_h),
                );

                let drag_rect = egui::Rect::from_min_max(
                    titlebar_rect.min,
                    egui::pos2(min_rect.min.x, titlebar_rect.max.y),
                );
                let drag_resp = ui.interact(
                    drag_rect,
                    ui.id().with("winui_titlebar_drag"),
                    egui::Sense::click_and_drag(),
                );
                if drag_resp.drag_started() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::StartDrag);
                }

                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(titlebar_rect.min.x + 10.0, titlebar_rect.center().y),
                    Vec2::splat(16.0),
                );
                if let Some(tex) = self
                    .icon_cache
                    .get_or_load_custom_icon(ctx, None, 0, &exe_path)
                {
                    ui.painter().image(
                        tex.id(),
                        icon_rect,
                        egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                        Color32::WHITE,
                    );
                }
                ui.painter().text(
                    egui::pos2(titlebar_rect.min.x + 26.0, titlebar_rect.center().y),
                    egui::Align2::LEFT_CENTER,
                    "Stack Icons",
                    egui::FontId::proportional(12.5),
                    palette.text_primary,
                );

                // 1. Кнопка «Свернуть»
                let min_resp =
                    ui.interact(min_rect, ui.id().with("caption_min"), egui::Sense::click());
                if min_resp.hovered() {
                    ui.painter()
                        .rect_filled(min_rect, CornerRadius::ZERO, palette.item_hover);
                }
                let c = min_rect.center();
                ui.painter().line_segment(
                    [egui::pos2(c.x - 5.0, c.y), egui::pos2(c.x + 5.0, c.y)],
                    Stroke::new(1.1, palette.text_primary),
                );
                if min_resp.clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Minimized(true));
                }

                // 2. Кнопка «Развернуть / Восстановить»
                let max_resp =
                    ui.interact(max_rect, ui.id().with("caption_max"), egui::Sense::click());
                if max_resp.hovered() {
                    ui.painter()
                        .rect_filled(max_rect, CornerRadius::ZERO, palette.item_hover);
                }

                let is_maximized = get_settings_hwnd()
                    .map(|h| unsafe {
                        IsZoomed(windows::Win32::Foundation::HWND(h as *mut _)).as_bool()
                    })
                    .unwrap_or(false);

                let mc = max_rect.center();
                if is_maximized {
                    draw_fluent_glyph(ui.painter(), mc, "\u{E923}", 10.0, palette.text_primary);
                } else {
                    draw_fluent_glyph(ui.painter(), mc, "\u{E922}", 10.0, palette.text_primary);
                }

                if max_resp.clicked() || drag_resp.double_clicked() {
                    if let Some(h_raw) = get_settings_hwnd() {
                        unsafe {
                            let h = windows::Win32::Foundation::HWND(h_raw as *mut _);
                            let _ = ShowWindow(
                                h,
                                if is_maximized {
                                    SW_RESTORE
                                } else {
                                    SW_MAXIMIZE
                                },
                            );
                        }
                    }
                }

                // 3. Кнопка «Закрыть»
                let close_resp = ui.interact(
                    close_rect,
                    ui.id().with("caption_close"),
                    egui::Sense::click(),
                );
                let close_fg = if close_resp.hovered() {
                    ui.painter().rect_filled(
                        close_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgb(196, 43, 28),
                    );
                    Color32::WHITE
                } else {
                    palette.text_primary
                };
                let cc = close_rect.center();
                ui.painter().line_segment(
                    [
                        egui::pos2(cc.x - 4.5, cc.y - 4.5),
                        egui::pos2(cc.x + 4.5, cc.y + 4.5),
                    ],
                    Stroke::new(1.15, close_fg),
                );
                ui.painter().line_segment(
                    [
                        egui::pos2(cc.x + 4.5, cc.y - 4.5),
                        egui::pos2(cc.x - 4.5, cc.y + 4.5),
                    ],
                    Stroke::new(1.15, close_fg),
                );
                if close_resp.clicked() {
                    std::process::exit(0);
                }
            });
        // Левая панель навигации (NavigationView по стандартам WinUI 3 Gallery)
        egui::SidePanel::left("winui_nav_panel")
            .exact_width(250.0)
            .resizable(false)
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(palette.nav_bg)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(12, 10)),
            )
            .show(ctx, |ui| {
                // Заголовок группы навигации
                ui.horizontal(|ui| {
                    ui.add_space(6.0);
                    ui.label(
                        RichText::new(t.my_stacks)
                            .size(12.0)
                            .strong()
                            .color(palette.text_secondary),
                    );
                });
                ui.add_space(8.0);

                // Кнопка «Создать новый стек» в стиле WinUI 3 AccentButton
                let (add_rect, add_resp) = ui.allocate_exact_size(
                    Vec2::new(ui.available_width(), 36.0),
                    egui::Sense::click(),
                );
                let add_bg = if add_resp.is_pointer_button_down_on() {
                    palette.accent.gamma_multiply(0.85)
                } else if add_resp.hovered() {
                    palette.accent.gamma_multiply(0.93)
                } else {
                    palette.accent
                };
                ui.painter()
                    .rect_filled(add_rect, CornerRadius::same(6), add_bg);

                // Нижний акцентный блик кнопки WinUI 3
                ui.painter().line_segment(
                    [
                        egui::pos2(add_rect.min.x + 6.0, add_rect.max.y - 0.5),
                        egui::pos2(add_rect.max.x - 6.0, add_rect.max.y - 0.5),
                    ],
                    Stroke::new(1.0, Color32::from_rgba_unmultiplied(0, 0, 0, 55)),
                );

                // Нативный глиф плюса (\u{E710}) + текст по центру кнопки
                let text_galley = ui.painter().layout_no_wrap(
                    t.create_new_stack.to_owned(),
                    egui::FontId::proportional(13.0),
                    palette.accent_text,
                );
                let total_content_w = 14.0 + 8.0 + text_galley.size().x;
                let start_x = add_rect.center().x - total_content_w * 0.5;
                draw_fluent_glyph(
                    ui.painter(),
                    egui::pos2(start_x + 7.0, add_rect.center().y),
                    "\u{E710}",
                    12.0,
                    palette.accent_text,
                );
                ui.painter().galley(
                    egui::pos2(
                        start_x + 22.0,
                        add_rect.center().y - text_galley.size().y * 0.5,
                    ),
                    text_galley,
                    palette.accent_text,
                );

                if add_resp.clicked() {
                    if let Some(folder) = rfd::FileDialog::new()
                        .set_title(t.select_folder_dialog)
                        .pick_folder()
                    {
                        let name = folder
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or(t.new_stack_default_name)
                            .to_string();
                        let ts = SystemTime::now()
                            .duration_since(UNIX_EPOCH)
                            .map(|d| d.as_millis())
                            .unwrap_or(0);
                        let id = format!("stack_{}", ts);
                        let profile = StackProfile::new(id, name, folder);
                        self.config.stacks.push(profile);
                        self.active_nav = NavSection::Stack(self.config.stacks.len() - 1);
                        self.save_quietly();
                        self.status_message = Some((t.stack_created_status.into(), false));
                    }
                }

                ui.add_space(10.0);
                let mut delete_idx: Option<usize> = None;
                // Оставляем место снизу под разделитель (12 px) и кнопку «Настройки» (40 px)
                let list_height = (ui.available_height() - 56.0).max(120.0);

                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .max_height(list_height)
                    .show(ui, |ui| {
                        ui.spacing_mut().item_spacing.y = 4.0;

                        if self.config.stacks.is_empty() {
                            ui.add_space(16.0);
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new(t.no_stacks_yet)
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                            });
                        }

                        // Сбрасываем состояние перетаскивания, если кнопка мыши отпущена
                        if self.dragging_stack.is_some() && !ctx.input(|i| i.pointer.primary_down())
                        {
                            self.dragging_stack = None;
                            self.save_quietly();
                        }

                        let pointer_pos = ctx.input(|i| i.pointer.interact_pos());
                        let mut swap_request: Option<(usize, usize)> = None;

                        for i in 0..self.config.stacks.len() {
                            let is_selected = self.active_nav == NavSection::Stack(i);
                            let is_dragged = self.dragging_stack == Some(i);
                            let stack_name = self.config.stacks[i].name.clone();
                            let folder_hint = self.config.stacks[i]
                                .target_folder
                                .to_string_lossy()
                                .to_string();
                            let icon_tex = self.icon_cache.get_or_load_custom_icon(
                                ctx,
                                self.config.stacks[i].icon_path.as_ref(),
                                self.config.stacks[i].icon_index,
                                &exe_path,
                            );

                            let row_height = 40.0;
                            let (rect, resp) = ui.allocate_exact_size(
                                Vec2::new(ui.available_width(), row_height),
                                egui::Sense::click_and_drag(),
                            );

                            // Определяем кнопку удаления заранее, чтобы перетаскивание не срабатывало при клике на крестик
                            let del_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.max.x - 16.0, rect.center().y),
                                Vec2::splat(24.0),
                            );
                            let del_hovered = ui.rect_contains_pointer(del_rect);

                            if resp.drag_started() && !del_hovered {
                                self.dragging_stack = Some(i);
                            }

                            if let (Some(drag_idx), Some(pos)) = (self.dragging_stack, pointer_pos)
                            {
                                ctx.set_cursor_icon(egui::CursorIcon::Grabbing);
                                if drag_idx != i && rect.contains(pos) {
                                    swap_request = Some((drag_idx, i));
                                }
                            }

                            let bg = if is_dragged {
                                palette.accent.gamma_multiply(0.16)
                            } else if is_selected {
                                palette.item_selected
                            } else if resp.hovered() && self.dragging_stack.is_none() {
                                palette.item_hover
                            } else {
                                Color32::TRANSPARENT
                            };
                            ui.painter().rect_filled(rect, CornerRadius::same(6), bg);

                            if is_dragged {
                                ui.painter().rect_stroke(
                                    rect,
                                    CornerRadius::same(6),
                                    Stroke::new(1.0, palette.accent.gamma_multiply(0.6)),
                                    egui::StrokeKind::Inside,
                                );
                            }

                            // Вертикальный индикатор-пилюля WinUI 3
                            if is_selected {
                                let pill = egui::Rect::from_center_size(
                                    egui::pos2(rect.min.x + 3.5, rect.center().y),
                                    Vec2::new(3.0, 16.0),
                                );
                                ui.painter().rect_filled(
                                    pill,
                                    CornerRadius::same(2),
                                    palette.accent,
                                );
                            }

                            // Иконка стека
                            let icon_rect = egui::Rect::from_center_size(
                                egui::pos2(rect.min.x + 22.0, rect.center().y),
                                Vec2::splat(20.0),
                            );
                            if let Some(tex) = icon_tex {
                                ui.painter().image(
                                    tex.id(),
                                    icon_rect,
                                    egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            }

                            // Название стека с безопасной обрезкой до кнопки удаления
                            let text_left = rect.min.x + 40.0;
                            let text_max_w = (rect.max.x - 34.0 - text_left).max(40.0);
                            let mut job = egui::text::LayoutJob::simple_singleline(
                                stack_name,
                                egui::FontId::proportional(13.5),
                                palette.text_primary,
                            );
                            job.wrap = egui::text::TextWrapping {
                                max_width: text_max_w,
                                max_rows: 1,
                                break_anywhere: true,
                                overflow_character: Some('…'),
                            };
                            let label_galley = ui.painter().layout_job(job);
                            ui.painter().galley(
                                egui::pos2(
                                    text_left,
                                    rect.center().y - label_galley.size().y * 0.5,
                                ),
                                label_galley,
                                palette.text_primary,
                            );

                            // Кнопка удаления с нативным глифом \u{E711}
                            if self.dragging_stack.is_none() && (resp.hovered() || del_hovered) {
                                if del_hovered {
                                    ui.painter().rect_filled(
                                        del_rect,
                                        CornerRadius::same(5),
                                        Color32::from_rgba_unmultiplied(220, 53, 69, 45),
                                    );
                                }
                                let del_color = if del_hovered {
                                    Color32::from_rgb(235, 87, 87)
                                } else {
                                    palette.text_secondary
                                };
                                draw_fluent_glyph(
                                    ui.painter(),
                                    del_rect.center(),
                                    "\u{E711}",
                                    9.5,
                                    del_color,
                                );
                            }

                            if resp.clicked() {
                                if del_hovered {
                                    delete_idx = Some(i);
                                } else {
                                    self.active_nav = NavSection::Stack(i);
                                    self.status_message = None;
                                }
                            }

                            if self.dragging_stack.is_none() {
                                if del_hovered {
                                    resp.on_hover_text(t.delete_stack);
                                } else {
                                    resp.on_hover_text(folder_hint);
                                }
                            }
                        }

                        // Применяем перестановку соседних элементов и корректируем активную вкладку
                        if let Some((from, to)) = swap_request {
                            let item = self.config.stacks.remove(from);
                            self.config.stacks.insert(to, item);
                            self.dragging_stack = Some(to);

                            if let NavSection::Stack(active_idx) = self.active_nav {
                                let new_active = if active_idx == from {
                                    to
                                } else if from < active_idx && active_idx <= to {
                                    active_idx - 1
                                } else if to <= active_idx && active_idx < from {
                                    active_idx + 1
                                } else {
                                    active_idx
                                };
                                self.active_nav = NavSection::Stack(new_active);
                            }
                        }
                    });

                if let Some(idx) = delete_idx {
                    let removed = self.config.stacks.remove(idx);
                    if let Ok(p) = shortcut_path_on_desktop(&removed) {
                        let _ = std::fs::remove_file(p);
                        let backup_p = shortcut_path_in_backup(&removed);
                        let _ = std::fs::remove_file(backup_p);
                        crate::shortcut::notify_desktop_changed();
                    }
                    let storage_p = shortcut_path_in_dock_storage(&removed);
                    let _ = std::fs::remove_file(storage_p);
                    self.config.desktop_positions.remove(&removed.id);
                    self.active_nav = if self.config.stacks.is_empty() {
                        NavSection::Stack(0)
                    } else {
                        NavSection::Stack(idx.min(self.config.stacks.len() - 1))
                    };

                    self.save_quietly();
                }
                // Нижний блок: разделитель + пункт «Настройки» (40 px, в едином ритме со стеками)
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    let is_settings_selected = self.active_nav == NavSection::Settings;
                    let (rect, resp) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 40.0),
                        egui::Sense::click(),
                    );
                    let bg = if is_settings_selected && resp.hovered() {
                        palette.item_hover
                    } else if is_settings_selected {
                        palette.item_selected
                    } else if resp.hovered() {
                        palette.item_hover
                    } else {
                        Color32::TRANSPARENT
                    };

                    ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
                    if is_settings_selected {
                        let pill = egui::Rect::from_center_size(
                            egui::pos2(rect.min.x + 3.5, rect.center().y),
                            Vec2::new(3.0, 16.0),
                        );
                        ui.painter()
                            .rect_filled(pill, CornerRadius::same(2), palette.accent);
                    }
                    paint_winui_gear(
                        ui.painter(),
                        egui::pos2(rect.min.x + 22.0, rect.center().y),
                        7.5,
                        palette.text_primary,
                    );
                    ui.painter().text(
                        egui::pos2(rect.min.x + 40.0, rect.center().y),
                        egui::Align2::LEFT_CENTER,
                        t.settings_title,
                        egui::FontId::proportional(13.5),
                        palette.text_primary,
                    );
                    if resp.clicked() {
                        self.active_nav = NavSection::Settings;
                        self.status_message = None;
                    }
                    // Тонкий системный разделитель WinUI 3 над пунктом «Настройки»
                    ui.add_space(4.0);
                    let (sep_rect, _) = ui.allocate_exact_size(
                        Vec2::new(ui.available_width(), 8.0),
                        egui::Sense::hover(),
                    );
                    ui.painter().line_segment(
                        [
                            egui::pos2(sep_rect.min.x + 6.0, sep_rect.center().y),
                            egui::pos2(sep_rect.max.x - 6.0, sep_rect.center().y),
                        ],
                        Stroke::new(1.0, palette.divider),
                    );
                });
            });
        // Правая рабочая область
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.content_bg)
                    .stroke(if is_dark {
                        Stroke::NONE
                    } else {
                        Stroke::new(1.0, palette.divider)
                    })
                    .corner_radius(CornerRadius {
                        nw: 8,
                        ne: 0,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::same(26)),
            )
            .show(ctx, |ui| match self.active_nav {
                NavSection::Settings => {
                    self.render_settings_page(ctx, ui, &palette, &exe_path, t);
                }
                NavSection::Stack(idx) => {
                    if idx < self.config.stacks.len() {
                        self.render_stack_editor_page(ctx, ui, idx, &palette, &exe_path, t);
                    } else if self.config.stacks.is_empty() {
                        self.render_welcome_guide_page(ui, &palette, t);
                    } else {
                        self.active_nav = NavSection::Stack(self.config.stacks.len() - 1);
                    }
                }
            });
    }
}
impl SettingsApp {
    /// Стартовый экран-инструкция, когда не создано ни одного стека (в духе Standalone Stack 2 + WinUI 3)
    fn render_welcome_guide_page(
        &mut self,
        ui: &mut egui::Ui,
        palette: &WinUiPalette,
        t: &Strings,
    ) {
        ui.label(
            RichText::new(t.welcome_title)
                .size(24.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.add_space(2.0);
        ui.label(
            RichText::new(t.welcome_subtitle)
                .size(13.0)
                .color(palette.text_secondary),
        );
        ui.add_space(16.0);
        winui_card(ui, palette, |ui| {
            ui.spacing_mut().item_spacing.y = 10.0;
            for (i, text) in t.welcome_steps.iter().enumerate() {
                ui.horizontal(|ui| {
                    let (badge_rect, _) =
                        ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
                    ui.painter().rect_filled(
                        badge_rect,
                        CornerRadius::same(11),
                        palette.accent.gamma_multiply(0.18),
                    );
                    ui.painter().text(
                        badge_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        format!("{}", i + 1),
                        egui::FontId::proportional(12.0),
                        palette.accent,
                    );

                    ui.add_space(8.0);
                    ui.add(
                        egui::Label::new(
                            RichText::new(*text).size(13.0).color(palette.text_primary),
                        )
                        .wrap(),
                    );
                });
            }
        });

        ui.add_space(16.0);

        if winui_button(
            ui,
            t.create_first_stack_btn,
            Some("\u{E710}"),
            true,
            palette,
        ) {
            if let Some(folder) = rfd::FileDialog::new()
                .set_title(t.select_folder_dialog)
                .pick_folder()
            {
                let name = folder
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or(t.new_stack_default_name)
                    .to_string();
                let ts = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .map(|d| d.as_millis())
                    .unwrap_or(0);
                let id = format!("stack_{}", ts);
                let profile = StackProfile::new(id, name, folder);
                self.config.stacks.push(profile);
                self.active_nav = NavSection::Stack(self.config.stacks.len() - 1);
                self.save_quietly();
                self.status_message = Some((t.stack_created_status.into(), false));
            }
        }
    }
    /// Страница «Настройки» в стиле WinUI 3 Gallery (SettingsCard + SettingsExpander)
    fn render_settings_page(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        palette: &WinUiPalette,
        exe_path: &std::path::Path,
        t: &Strings,
    ) {
        ui.label(
            RichText::new(t.settings)
                .size(26.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.add_space(16.0);

        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                ui.label(
                    RichText::new(t.appearance_section)
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);

                // Карточка: Язык интерфейса
                winui_settings_card(
                    ui,
                    palette,
                    |p, c, col| draw_fluent_glyph(p, c, "\u{E774}", 16.0, col),
                    t.language_title,
                    t.language_subtitle,
                    |ui| {
                        let current_label = match self.config.language {
                            AppLanguage::System => t.lang_system,
                            AppLanguage::Russian => t.lang_russian,
                            AppLanguage::Belarusian => t.lang_belarusian,
                            AppLanguage::English => t.lang_english,
                            AppLanguage::French => t.lang_french,
                        };
                        let options = [
                            (AppLanguage::System, t.lang_system),
                            (AppLanguage::Belarusian, t.lang_belarusian),
                            (AppLanguage::English, t.lang_english),
                            (AppLanguage::French, t.lang_french),
                            (AppLanguage::Russian, t.lang_russian),
                        ];
                        if winui_combobox(
                            ui,
                            "settings_lang_combo",
                            &mut self.config.language,
                            current_label,
                            &options,
                            165.0,
                            palette,
                        ) {
                            self.save_quietly();
                            self.update_outcome = None;
                            let new_t = tr(resolve_lang(self.config.language));
                            ctx.send_viewport_cmd(egui::ViewportCommand::Title(
                                new_t.window_title.to_string(),
                            ));
                        }
                    },
                );

                ui.add_space(6.0);

                // Карточка 1: Тема приложения
                winui_settings_card(
                    ui,
                    palette,
                    paint_palette_icon,
                    t.theme_title,
                    t.theme_subtitle,
                    |ui| {
                        let theme_label = match self.config.theme {
                            ThemeSetting::System => t.theme_system,
                            ThemeSetting::Light => t.theme_light,
                            ThemeSetting::Dark => t.theme_dark,
                        };
                        let options = [
                            (ThemeSetting::System, t.theme_system),
                            (ThemeSetting::Light, t.theme_light),
                            (ThemeSetting::Dark, t.theme_dark),
                        ];
                        if winui_combobox(
                            ui,
                            "settings_theme_combo",
                            &mut self.config.theme,
                            theme_label,
                            &options,
                            215.0,
                            palette,
                        ) {
                            apply_theme_preference(ctx, self.config.theme);
                            self.save_quietly();
                        }
                    },
                );

                ui.add_space(6.0);

                // Карточка: Открытие стека
                winui_settings_card(
                    ui,
                    palette,
                    |p, c, col| draw_fluent_glyph(p, c, "\u{E8B0}", 16.0, col),
                    t.open_trigger_title,
                    t.open_trigger_subtitle,
                    |ui| {
                        let trigger_label = match self.config.stack_open_trigger {
                            StackOpenTrigger::Hover => t.trigger_hover,
                            StackOpenTrigger::SingleClick => t.trigger_single_click,
                            StackOpenTrigger::DoubleClick => t.trigger_double_click,
                        };
                        let options = [
                            (StackOpenTrigger::Hover, t.trigger_hover),
                            (StackOpenTrigger::SingleClick, t.trigger_single_click),
                            (StackOpenTrigger::DoubleClick, t.trigger_double_click),
                        ];
                        if winui_combobox(
                            ui,
                            "settings_open_trigger_combo",
                            &mut self.config.stack_open_trigger,
                            trigger_label,
                            &options,
                            215.0,
                            palette,
                        ) {
                            self.save_quietly();
                        }
                    },
                );

                ui.add_space(6.0);

                // Карточка: Показывать название стека в сетке
                winui_settings_card(
                    ui,
                    palette,
                    |p, c, col| draw_fluent_glyph(p, c, "\u{E8D2}", 16.0, col),
                    t.show_grid_title_title,
                    t.show_grid_title_subtitle,
                    |ui| {
                        if winui_toggle_switch(
                            ui,
                            &mut self.config.show_stack_title_in_grid,
                            palette,
                        ) {
                            self.save_quietly();
                        }
                        ui.add_space(8.0);
                        let status_text = if self.config.show_stack_title_in_grid {
                            t.on_label
                        } else {
                            t.off_label
                        };
                        ui.label(
                            RichText::new(status_text)
                                .size(13.0)
                                .color(palette.text_secondary),
                        );
                    },
                );
                ui.add_space(6.0);

                // Карточка 2: Режим Док-панели
                let dock_card_radius = if self.config.dock_mode {
                    CornerRadius {
                        nw: 6,
                        ne: 6,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    CornerRadius::same(6)
                };

                Frame::new()
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0, palette.card_border))
                    .corner_radius(dock_card_radius)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 8.0).max(100.0));
                        ui.horizontal(|ui| {
                            let (icon_rect, _) =
                                ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                            paint_dock_icon(ui.painter(), icon_rect.center(), palette.text_primary);

                            ui.add_space(10.0);
                            let left_text_w = (ui.available_width() - 135.0).max(160.0);
                            ui.allocate_ui(Vec2::new(left_text_w, 36.0), |ui| {
                                ui.vertical(|ui| {
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(t.dock_title)
                                                .size(13.5)
                                                .color(palette.text_primary),
                                        )
                                        .wrap(),
                                    );
                                    ui.add(
                                        egui::Label::new(
                                            RichText::new(t.dock_subtitle)
                                                .size(11.5)
                                                .color(palette.text_secondary),
                                        )
                                        .wrap(),
                                    );
                                });
                            });

                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let mut dock_enabled = self.config.dock_mode;
                                    if winui_toggle_switch(ui, &mut dock_enabled, palette) {
                                        if dock_enabled {
                                            match move_stacks_to_dock(&mut self.config) {
                                                Ok(_) => {
                                                    if self.config.dock_recycle_bin {
                                                        let _ =
                                                            set_desktop_recycle_bin_hidden(true);
                                                    }
                                                    self.launch_dock_process();
                                                    self.status_message = Some((
                                                        t.stacks_moved_to_dock.into(),
                                                        false,
                                                    ));
                                                }
                                                Err(e) => {
                                                    self.config.dock_mode = false;
                                                    self.status_message =
                                                        Some((e.to_string(), true));
                                                }
                                            }
                                        } else {
                                            if self.dock_autostart {
                                                let _ = set_dock_autostart(false);
                                                self.dock_autostart = false;
                                            }
                                            if self.config.dock_recycle_bin {
                                                let _ = set_desktop_recycle_bin_hidden(false);
                                                self.config.dock_recycle_bin = false;
                                            }
                                            match restore_stacks_to_desktop(&mut self.config) {
                                                Ok(_) => {
                                                    self.status_message = Some((
                                                        t.stacks_restored_to_desktop.into(),
                                                        false,
                                                    ));
                                                }
                                                Err(e) => {
                                                    self.status_message =
                                                        Some((e.to_string(), true));
                                                }
                                            }
                                        }
                                    }

                                    let state_text = if self.config.dock_mode {
                                        t.on_label
                                    } else {
                                        t.off_label
                                    };
                                    ui.label(
                                        RichText::new(state_text)
                                            .size(12.5)
                                            .color(palette.text_secondary),
                                    );
                                },
                            );
                        });
                    });

                // Раскрывающаяся нижняя часть карточки Дока (в 2 строки без обрезания)
                if self.config.dock_mode {
                    let sub_bg = if ctx.style().visuals.dark_mode {
                        Color32::from_rgba_unmultiplied(38, 38, 42, 235)
                    } else {
                        Color32::from_rgba_unmultiplied(244, 244, 247, 245)
                    };
                    Frame::new()
                        .fill(sub_bg)
                        .stroke(Stroke::new(1.0, palette.card_border))
                        .corner_radius(CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: 6,
                            se: 6,
                        })
                        .inner_margin(Margin::symmetric(16, 12))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 8.0).max(100.0));
                            ui.vertical(|ui| {
                                // Строка 1: Расположение и Отступ
                                ui.horizontal(|ui| {
                                    ui.set_min_height(32.0);
                                    ui.add_space(34.0);
                                    ui.label(
                                        RichText::new(t.dock_position_label)
                                            .size(12.5)
                                            .color(palette.text_secondary),
                                    );
                                    let pos_label = match self.config.dock_position {
                                        DockPosition::Bottom => t.pos_bottom,
                                        DockPosition::Top => t.pos_top,
                                        DockPosition::Left => t.pos_left,
                                        DockPosition::Right => t.pos_right,
                                    };
                                    let pos_options = [
                                        (DockPosition::Bottom, t.pos_bottom),
                                        (DockPosition::Top, t.pos_top),
                                        (DockPosition::Left, t.pos_left),
                                        (DockPosition::Right, t.pos_right),
                                    ];
                                    if winui_combobox(
                                        ui,
                                        "settings_dock_pos",
                                        &mut self.config.dock_position,
                                        pos_label,
                                        &pos_options,
                                        115.0,
                                        palette,
                                    ) {
                                        self.save_quietly();
                                    }

                                    ui.add_space(20.0);
                                    ui.label(
                                        RichText::new(t.dock_margin_label)
                                            .size(12.5)
                                            .color(palette.text_secondary),
                                    );
                                    if winui_numberbox(
                                        ui,
                                        "settings_dock_margin",
                                        &mut self.config.dock_margin,
                                        6.0,
                                        200.0,
                                        2.0,
                                        " px",
                                        palette,
                                    ) {
                                        self.save_quietly();
                                    }
                                });

                                ui.add_space(10.0);

                                // Строка 2: Автозапуск Дока
                                ui.horizontal(|ui| {
                                    ui.add_space(34.0);
                                    if winui_checkbox(
                                        ui,
                                        &mut self.dock_autostart,
                                        t.dock_autostart,
                                        palette,
                                    ) {
                                        if let Err(e) = set_dock_autostart(self.dock_autostart) {
                                            self.dock_autostart = !self.dock_autostart;
                                            self.status_message =
                                                Some((format!("Ошибка автозапуска: {}", e), true));
                                        }
                                    }
                                });
                                ui.add_space(8.0);

                                // Строка 3: Переместить Корзину в Док
                                ui.horizontal(|ui| {
                                    ui.add_space(34.0);
                                    if winui_checkbox(
                                        ui,
                                        &mut self.config.dock_recycle_bin,
                                        t.dock_recycle_bin,
                                        palette,
                                    ) {
                                        if let Err(e) = set_desktop_recycle_bin_hidden(
                                            self.config.dock_recycle_bin,
                                        ) {
                                            self.config.dock_recycle_bin =
                                                !self.config.dock_recycle_bin;
                                            self.status_message = Some((
                                                format!("Ошибка управления Корзиной: {}", e),
                                                true,
                                            ));
                                        } else {
                                            self.save_quietly();
                                        }
                                    }
                                });
                                ui.add_space(8.0);

                                // Строка 4: Показывать названия под иконками (только в горизонтальном Доке)
                                let is_horiz = matches!(
                                    self.config.dock_position,
                                    DockPosition::Bottom | DockPosition::Top
                                );
                                ui.horizontal(|ui| {
                                    ui.add_space(34.0);
                                    ui.add_enabled_ui(is_horiz, |ui| {
                                        if winui_checkbox(
                                            ui,
                                            &mut self.config.dock_show_labels,
                                            t.dock_show_labels,
                                            palette,
                                        ) {
                                            self.save_quietly();
                                        }
                                    });
                                });
                            });
                        });
                }

                if let Some((msg, is_err)) = &self.status_message {
                    ui.add_space(8.0);
                    let color = if *is_err {
                        Color32::from_rgb(235, 87, 87)
                    } else {
                        palette.accent
                    };
                    ui.label(RichText::new(msg).size(12.5).color(color));
                }

                ui.add_space(20.0);

                // Карточка «Резервная копия»
                winui_card(ui, palette, |ui| {
                    ui.horizontal(|ui| {
                        // Глиф архива/сохранения в стиле WinUI 3
                        let (icon_box, _) =
                            ui.allocate_exact_size(Vec2::new(28.0, 36.0), egui::Sense::hover());
                        draw_fluent_glyph(
                            ui.painter(),
                            icon_box.center(),
                            "\u{E74E}",
                            18.0,
                            palette.text_primary,
                        );

                        ui.add_space(10.0);

                        ui.vertical(|ui| {
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.label(
                                RichText::new(t.backup_title)
                                    .size(14.5)
                                    .strong()
                                    .color(palette.text_primary),
                            );
                            ui.label(
                                RichText::new(t.backup_desc)
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if winui_button(ui, t.backup_btn, None, false, palette) {
                                for stack in &self.config.stacks {
                                    remove_outdated_stack_shortcuts(stack);
                                    let backup_path = shortcut_path_in_backup(stack);
                                    let _ = create_or_update_shortcut(stack, &backup_path);
                                }
                                self.backup_status = Some(t.backup_done_status.to_string());
                            }
                        });
                    });
                });

                if let Some(msg) = &self.backup_status {
                    ui.add_space(4.0);
                    ui.label(RichText::new(msg).size(12.5).color(palette.accent));
                }

                ui.add_space(20.0);
                // Секция 2: О программе (SettingsExpander)
                ui.label(
                    RichText::new(t.about_section)
                        .size(13.5)
                        .strong()
                        .color(palette.text_primary),
                );
                ui.add_space(8.0);
                let about_header_radius = if self.about_expanded {
                    CornerRadius {
                        nw: 6,
                        ne: 6,
                        sw: 0,
                        se: 0,
                    }
                } else {
                    CornerRadius::same(6)
                };
                let header_resp = Frame::new()
                    .fill(palette.card_bg)
                    .stroke(Stroke::new(1.0, palette.card_border))
                    .corner_radius(about_header_radius)
                    .inner_margin(Margin::symmetric(16, 14))
                    .show(ui, |ui| {
                        ui.set_width((ui.available_width() - 8.0).max(100.0));
                        let row_resp = ui.horizontal(|ui| {
                            let (icon_box, _) =
                                ui.allocate_exact_size(Vec2::splat(28.0), egui::Sense::hover());
                            if let Some(tex) = self
                                .icon_cache
                                .get_or_load_custom_icon(ctx, None, 0, exe_path)
                            {
                                ui.painter().image(
                                    tex.id(),
                                    icon_box,
                                    egui::Rect::from_min_max(
                                        egui::pos2(0.0, 0.0),
                                        egui::pos2(1.0, 1.0),
                                    ),
                                    Color32::WHITE,
                                );
                            }
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new("Stack Icons")
                                        .size(13.5)
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    RichText::new(t.about_copyright)
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                );
                            });
                            ui.with_layout(
                                egui::Layout::right_to_left(egui::Align::Center),
                                |ui| {
                                    let (chev_rect, _) = ui.allocate_exact_size(
                                        Vec2::splat(20.0),
                                        egui::Sense::hover(),
                                    );
                                    paint_chevron(
                                        ui.painter(),
                                        chev_rect.center(),
                                        self.about_expanded,
                                        palette.text_secondary,
                                    );
                                    ui.add_space(6.0);
                                    ui.label(
                                        RichText::new(env!("CARGO_PKG_VERSION"))
                                            .size(12.5)
                                            .color(palette.text_secondary),
                                    );
                                },
                            );
                        });
                        row_resp.response.interact(egui::Sense::click())
                    });
                if header_resp.inner.clicked() {
                    self.about_expanded = !self.about_expanded;
                }
                if self.about_expanded {
                    let sub_bg = if ctx.style().visuals.dark_mode {
                        Color32::from_rgba_unmultiplied(38, 38, 42, 220)
                    } else {
                        Color32::from_rgba_unmultiplied(244, 244, 247, 235)
                    };
                    Frame::new()
                        .fill(sub_bg)
                        .stroke(Stroke::new(1.0, palette.card_border))
                        .corner_radius(CornerRadius {
                            nw: 0,
                            ne: 0,
                            sw: 6,
                            se: 6,
                        })
                        .inner_margin(Margin::symmetric(16, 14))
                        .show(ui, |ui| {
                            ui.set_width((ui.available_width() - 8.0).max(100.0));
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(t.about_desc)
                                        .size(12.5)
                                        .color(palette.text_secondary),
                                );
                                ui.add_space(10.0);
                                ui.label(
                                    RichText::new(t.about_authors)
                                        .size(12.5)
                                        .strong()
                                        .color(palette.text_primary),
                                );
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    winui_hyperlink_button(
                                        ui,
                                        t.about_author_name,
                                        "https://vk.ru/marfalbert/",
                                        12.5,
                                        palette,
                                    );
                                    ui.label(
                                        RichText::new(t.about_author_role)
                                            .size(12.5)
                                            .color(palette.text_primary),
                                    );
                                });
                                ui.label(
                                    RichText::new(t.about_ai_role)
                                        .size(12.5)
                                        .color(palette.text_primary),
                                );
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(t.about_inspired)
                                        .size(11.5)
                                        .italics()
                                        .color(palette.text_secondary),
                                );
                                ui.add_space(10.0);
                                ui.separator();
                                ui.add_space(8.0);
                                ui.label(
                                    RichText::new(t.about_license)
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                );
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    ui.label(
                                        RichText::new(t.about_source_prefix)
                                            .size(12.0)
                                            .color(palette.text_secondary),
                                    );
                                    winui_hyperlink_button(
                                        ui,
                                        "GitHub",
                                        "https://github.com/antonastdesign/StackIcons/",
                                        12.0,
                                        palette,
                                    );
                                });

                                ui.add_space(6.0);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 2.0;
                                    ui.label(
                                        RichText::new(t.about_more_prefix)
                                            .size(12.0)
                                            .color(palette.text_secondary),
                                    );
                                    winui_hyperlink_button(
                                        ui,
                                        t.about_vk_name,
                                        "https://vk.ru/stackicons/",
                                        12.0,
                                        palette,
                                    );
                                    ui.label(
                                        RichText::new(t.about_and)
                                            .size(12.0)
                                            .color(palette.text_secondary),
                                    );
                                    winui_hyperlink_button(
                                        ui,
                                        "Reddit",
                                        "https://www.reddit.com/r/stackicons/",
                                        12.0,
                                        palette,
                                    );
                                });
                            });
                        });
                }
                ui.add_space(6.0);

                // Карточка проверки обновлений в стиле Центра обновления Windows
                winui_card(ui, palette, |ui| {
                    ui.horizontal(|ui| {
                        // Составная иконка 32x32 в стиле Безопасности Windows (круговые стрелки + мини-бейдж в углу)
                        let (icon_box, _) =
                            ui.allocate_exact_size(Vec2::new(32.0, 38.0), egui::Sense::hover());
                        let main_center = icon_box.center() - Vec2::new(2.0, 1.0);

                        // Основной глиф круговых стрелок обновления (\u{E895})
                        draw_fluent_glyph(
                            ui.painter(),
                            main_center,
                            "\u{E895}",
                            22.0,
                            palette.text_primary,
                        );

                        // Маленький кружок статуса в правом нижнем углу
                        let (badge_color, badge_glyph, title_text) = if self.update_checking {
                            (palette.accent, "\u{E895}", t.update_checking.to_string())
                        } else {
                            match &self.update_outcome {
                                Some(UpdateCheckOutcome::UpToDate) => (
                                    Color32::from_rgb(16, 124, 16),
                                    "\u{E73E}",
                                    t.update_up_to_date.to_string(),
                                ),
                                Some(UpdateCheckOutcome::UpdateAvailable(ver)) => (
                                    palette.accent,
                                    "\u{E896}",
                                    format!("{} {}", t.update_available_prefix, ver),
                                ),
                                Some(UpdateCheckOutcome::Error) => (
                                    Color32::from_rgb(209, 52, 56),
                                    "\u{E711}",
                                    t.update_error.to_string(),
                                ),
                                None => {
                                    if self.config.last_update_check_ts.is_some() {
                                        (
                                            Color32::from_rgb(16, 124, 16),
                                            "\u{E73E}",
                                            t.update_up_to_date.to_string(),
                                        )
                                    } else {
                                        (
                                            palette.text_secondary,
                                            "\u{E946}",
                                            t.update_not_checked.to_string(),
                                        )
                                    }
                                }
                            }
                        };

                        let badge_center = egui::pos2(icon_box.max.x - 8.0, icon_box.max.y - 10.0);
                        // Тонкая обводка в цвет карточки, чтобы кружок аккуратно отделялся от стрелок
                        ui.painter()
                            .circle_filled(badge_center, 7.5, palette.card_bg);
                        ui.painter().circle_filled(badge_center, 6.2, badge_color);
                        draw_fluent_glyph(
                            ui.painter(),
                            badge_center,
                            badge_glyph,
                            7.5,
                            Color32::WHITE,
                        );

                        ui.add_space(10.0);

                        // Текстовый блок, выровненный по вертикальному центру карточки
                        let has_update = matches!(
                            self.update_outcome,
                            Some(UpdateCheckOutcome::UpdateAvailable(_))
                        );
                        let buttons_reserve = if has_update { 390.0 } else { 245.0 };
                        let text_max_w = (ui.available_width() - buttons_reserve).max(120.0);

                        ui.vertical(|ui| {
                            ui.set_max_width(text_max_w);
                            ui.add_space(2.0);
                            ui.spacing_mut().item_spacing.y = 2.0;
                            ui.add(
                                egui::Label::new(
                                    RichText::new(title_text)
                                        .size(14.5)
                                        .strong()
                                        .color(palette.text_primary),
                                )
                                .wrap(),
                            );
                            let sub_text = format_last_check(self.config.last_update_check_ts, t);
                            ui.add(
                                egui::Label::new(
                                    RichText::new(sub_text)
                                        .size(12.0)
                                        .color(palette.text_secondary),
                                )
                                .wrap(),
                            );
                        });

                        // Кнопки справа: «Скачать с GitVerse / GitHub» (если есть новая версия) и «Проверить наличие обновлений»
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            ui.add_enabled_ui(!self.update_checking, |ui| {
                                let is_primary = !matches!(
                                    self.update_outcome,
                                    Some(UpdateCheckOutcome::UpdateAvailable(_))
                                );
                                if winui_button(ui, t.update_check_btn, None, is_primary, palette) {
                                    self.update_checking = true;
                                    let active_lang = resolve_lang(self.config.language);
                                    let (tx, rx) = mpsc::channel();
                                    self.update_rx = Some(rx);
                                    std::thread::spawn(move || {
                                        let res = check_for_updates(active_lang);
                                        let _ = tx.send(res);
                                    });
                                }
                            });

                            if matches!(
                                self.update_outcome,
                                Some(UpdateCheckOutcome::UpdateAvailable(_))
                            ) {
                                ui.add_space(6.0);
                                if winui_button(
                                    ui,
                                    t.update_download_btn,
                                    Some("\u{E896}"),
                                    true,
                                    palette,
                                ) {
                                    ctx.open_url(egui::OpenUrl::new_tab(t.update_download_url));
                                }
                            }
                        });
                    });
                });
            });
    }

    /// Страница редактирования выбранного стека в стиле WinUI 3
    fn render_stack_editor_page(
        &mut self,
        ctx: &egui::Context,
        ui: &mut egui::Ui,
        idx: usize,
        palette: &WinUiPalette,
        exe_path: &std::path::Path,
        t: &Strings,
    ) {
        let mut changed = false;
        let stack_title = self.config.stacks[idx].name.clone();
        ui.label(
            RichText::new(format!("{}: «{}»", t.stack_editor_title, stack_title))
                .size(24.0)
                .strong()
                .color(palette.text_primary),
        );
        ui.add_space(16.0);

        egui::ScrollArea::vertical()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded)
            .show(ui, |ui| {
                // Карточка 1: Название стека
                winui_card(ui, palette, |ui| {
                    ui.label(
                        RichText::new(t.stack_name_label)
                            .size(13.5)
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);
                    let w = ui.available_width();
                    if winui_textbox(ui, &mut self.config.stacks[idx].name, w, palette) {
                        changed = true;
                    }
                });

                ui.add_space(8.0);

                // Карточка 2: Целевая папка
                winui_card(ui, palette, |ui| {
                    ui.label(
                        RichText::new(t.stack_folder_label)
                            .size(13.5)
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);
                    let row_w = ui.available_width();
                    ui.allocate_ui(Vec2::new(row_w, 32.0), |ui| {
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if winui_button(ui, t.browse, Some("\u{E838}"), false, palette) {
                                if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                    self.config.stacks[idx].target_folder = folder;
                                    changed = true;
                                }
                            }
                            ui.add_space(8.0);
                            let mut path_str = self.config.stacks[idx]
                                .target_folder
                                .to_string_lossy()
                                .to_string();
                            let box_w = ui.available_width().max(120.0);
                            if winui_textbox(ui, &mut path_str, box_w, palette) {
                                self.config.stacks[idx].target_folder = path_str.into();
                                changed = true;
                            }
                        });
                    });
                });

                ui.add_space(8.0);

                // Карточка 3: Режим раскрытия (SettingsCard-компоновка + NumberBox)
                winui_card(ui, palette, |ui| {
                    ui.horizontal(|ui| {
                        let left_w = (ui.available_width() - 165.0).max(140.0);
                        ui.allocate_ui(Vec2::new(left_w, 36.0), |ui| {
                            ui.vertical(|ui| {
                                ui.label(
                                    RichText::new(t.stack_mode_title)
                                        .size(13.5)
                                        .color(palette.text_primary),
                                );
                                ui.label(
                                    RichText::new(t.stack_mode_subtitle)
                                        .size(11.5)
                                        .color(palette.text_secondary),
                                );
                            });
                        });

                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let mode_label = match self.config.stacks[idx].mode {
                                DisplayMode::Auto => t.mode_auto,
                                DisplayMode::Fan => t.mode_fan,
                                DisplayMode::Grid => t.mode_grid,
                            };
                            let mode_options = [
                                (DisplayMode::Auto, t.mode_auto),
                                (DisplayMode::Fan, t.mode_fan),
                                (DisplayMode::Grid, t.mode_grid),
                            ];
                            if winui_combobox(
                                ui,
                                "stack_display_mode_combo",
                                &mut self.config.stacks[idx].mode,
                                mode_label,
                                &mode_options,
                                145.0,
                                palette,
                            ) {
                                changed = true;
                            }
                        });
                    });

                    ui.add_space(12.0);
                    ui.separator();
                    ui.add_space(10.0);

                    ui.horizontal(|ui| {
                        ui.set_min_height(32.0);
                        ui.label(
                            RichText::new(t.grid_columns_label)
                                .size(12.5)
                                .color(palette.text_secondary),
                        );
                        let mut cols_f32 = self.config.stacks[idx].grid_columns as f32;
                        if winui_numberbox(
                            ui,
                            "stack_grid_cols",
                            &mut cols_f32,
                            2.0,
                            12.0,
                            1.0,
                            "",
                            palette,
                        ) {
                            self.config.stacks[idx].grid_columns = cols_f32.round() as usize;
                            changed = true;
                        }

                        if self.config.stacks[idx].mode == DisplayMode::Auto {
                            ui.add_space(20.0);
                            ui.label(
                                RichText::new(t.auto_threshold_label)
                                    .size(12.5)
                                    .color(palette.text_secondary),
                            );
                            let mut thresh_f32 = self.config.stacks[idx].auto_grid_threshold as f32;
                            if winui_numberbox(
                                ui,
                                "stack_auto_thresh",
                                &mut thresh_f32,
                                3.0,
                                30.0,
                                1.0,
                                "",
                                palette,
                            ) {
                                self.config.stacks[idx].auto_grid_threshold =
                                    thresh_f32.round() as usize;
                                changed = true;
                            }
                        }
                    });
                });

                ui.add_space(8.0);

                // Карточка 4: Иконка ярлыка стека
                winui_card(ui, palette, |ui| {
                    ui.label(
                        RichText::new(t.stack_icon_label)
                            .size(13.5)
                            .color(palette.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.horizontal(|ui| {
                        let (preview_rect, _) =
                            ui.allocate_exact_size(Vec2::splat(56.0), egui::Sense::hover());
                        ui.painter().rect(
                            preview_rect,
                            CornerRadius::same(8),
                            palette.nav_bg,
                            Stroke::new(1.0, palette.card_border),
                            egui::StrokeKind::Inside,
                        );
                        if let Some(tex) = self.icon_cache.get_or_load_custom_icon(
                            ctx,
                            self.config.stacks[idx].icon_path.as_ref(),
                            self.config.stacks[idx].icon_index,
                            exe_path,
                        ) {
                            let img_rect = preview_rect.shrink(6.0);
                            ui.painter().image(
                                tex.id(),
                                img_rect,
                                egui::Rect::from_min_max(
                                    egui::pos2(0.0, 0.0),
                                    egui::pos2(1.0, 1.0),
                                ),
                                Color32::WHITE,
                            );
                        }
                        ui.add_space(10.0);
                        ui.vertical(|ui| {
                            let icon_desc = self.config.stacks[idx]
                                .icon_path
                                .as_ref()
                                .map(|p| p.to_string_lossy().to_string())
                                .unwrap_or_else(|| t.default_app_icon.into());
                            ui.label(
                                RichText::new(icon_desc)
                                    .size(12.0)
                                    .color(palette.text_secondary),
                            );
                            ui.add_space(8.0);
                            ui.horizontal(|ui| {
                                if winui_button(
                                    ui,
                                    t.choose_icon_btn,
                                    Some("\u{EB9F}"),
                                    false,
                                    palette,
                                ) {
                                    let mut dialog = rfd::FileDialog::new()
                                        .add_filter(t.choose_icon_filter, &["ico", "exe", "dll"]);
                                    if let Some(icons_dir) = ensure_user_icons_dir() {
                                        dialog = dialog.set_directory(icons_dir);
                                    }
                                    if let Some(file) = dialog.pick_file() {
                                        self.config.stacks[idx].icon_path = Some(file);
                                        self.config.stacks[idx].icon_index = 0;
                                        changed = true;
                                    }
                                }
                                if self.config.stacks[idx].icon_path.is_some() {
                                    ui.add_space(6.0);
                                    if winui_button(ui, t.reset, Some("\u{E72C}"), false, palette) {
                                        self.config.stacks[idx].icon_path = None;
                                        self.config.stacks[idx].icon_index = 0;
                                        changed = true;
                                    }
                                }
                            });
                        });
                    });
                });
                ui.add_space(16.0);
                // Нижние кнопки действий с нативным глифом \u{E768} (Play)
                ui.horizontal(|ui| {
                    let stack_id = self.config.stacks[idx].id.clone();
                    if winui_button(ui, t.test_expand_btn, Some("\u{E768}"), false, palette) {
                        self.launch_test_stack(&stack_id);
                    }
                    ui.add_space(8.0);
                    let (shortcut_btn_label, shortcut_glyph) = if self.config.dock_mode {
                        (t.update_dock_stack_btn, "\u{E72C}")
                    } else {
                        (t.update_desktop_shortcut_btn, "\u{E707}")
                    };
                    if winui_button(ui, shortcut_btn_label, Some(shortcut_glyph), true, palette) {
                        let profile = self.config.stacks[idx].clone();
                        match self.sync_stack_shortcut(&profile) {
                            Ok(_) => {
                                self.status_message =
                                    Some((t.shortcut_updated_status.into(), false));
                            }
                            Err(e) => {
                                self.status_message = Some((format!("Ошибка ярлыка: {}", e), true));
                            }
                        }
                    }
                });
                if let Some((msg, is_err)) = &self.status_message {
                    ui.add_space(8.0);
                    let color = if *is_err {
                        Color32::from_rgb(235, 87, 87)
                    } else {
                        palette.accent
                    };
                    ui.label(RichText::new(msg).size(12.5).color(color));
                }
            });
        if changed {
            self.save_quietly();
        }
    }
}
/// Строка настройки в стиле WinUI 3 SettingsCard
fn winui_settings_card(
    ui: &mut egui::Ui,
    palette: &WinUiPalette,
    draw_icon: impl FnOnce(&egui::Painter, egui::Pos2, Color32),
    title: &str,
    subtitle: &str,
    right_control: impl FnOnce(&mut egui::Ui),
) {
    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.card_border))
        .corner_radius(CornerRadius::same(6))
        .inner_margin(Margin::symmetric(16, 14))
        .show(ui, |ui| {
            let inner_w = (ui.available_width() - 8.0).max(100.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            ui.horizontal(|ui| {
                let (icon_rect, _) =
                    ui.allocate_exact_size(Vec2::splat(24.0), egui::Sense::hover());
                draw_icon(ui.painter(), icon_rect.center(), palette.text_primary);

                ui.add_space(10.0);
                let text_max_w = (inner_w - 265.0).max(160.0);
                ui.allocate_ui(Vec2::new(text_max_w, 36.0), |ui| {
                    ui.vertical(|ui| {
                        ui.add(
                            egui::Label::new(
                                RichText::new(title).size(13.5).color(palette.text_primary),
                            )
                            .wrap(),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(subtitle)
                                    .size(11.5)
                                    .color(palette.text_secondary),
                            )
                            .wrap(),
                        );
                    });
                });

                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    right_control(ui);
                });
            });
        });
}

fn winui_card(ui: &mut egui::Ui, palette: &WinUiPalette, add_contents: impl FnOnce(&mut egui::Ui)) {
    Frame::new()
        .fill(palette.card_bg)
        .stroke(Stroke::new(1.0, palette.card_border))
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::same(14))
        .show(ui, |ui| {
            let inner_w = (ui.available_width() - 8.0).max(100.0);
            ui.set_width(inner_w);
            ui.set_max_width(inner_w);
            add_contents(ui);
        });
}
fn winui_toggle_switch(ui: &mut egui::Ui, on: &mut bool, palette: &WinUiPalette) -> bool {
    let desired_size = Vec2::new(40.0, 20.0);
    let (rect, mut resp) = ui.allocate_exact_size(desired_size, egui::Sense::click());
    if resp.clicked() {
        *on = !*on;
        resp.mark_changed();
    }
    let how_on = ui.ctx().animate_bool_responsive(resp.id, *on);
    let bg = if *on {
        palette.accent
    } else {
        Color32::TRANSPARENT
    };
    let border = if *on {
        Stroke::NONE
    } else {
        Stroke::new(1.2, palette.text_secondary)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(10),
        bg,
        border,
        egui::StrokeKind::Inside,
    );
    let circle_x = egui::lerp((rect.min.x + 10.0)..=(rect.max.x - 10.0), how_on);
    let thumb_color = if *on {
        palette.accent_text
    } else {
        palette.text_secondary
    };
    ui.painter()
        .circle_filled(egui::pos2(circle_x, rect.center().y), 6.0, thumb_color);
    resp.changed()
}

/// Нативный выпадающий список в стиле WinUI 3 ComboBox + MenuFlyout с мягкой тенью
fn winui_combobox<T: PartialEq + Copy>(
    ui: &mut egui::Ui,
    id_salt: &str,
    current_value: &mut T,
    selected_text: &str,
    options: &[(T, &str)],
    width: f32,
    palette: &WinUiPalette,
) -> bool {
    let is_dark = ui.ctx().style().visuals.dark_mode;
    let state_id = ui.make_persistent_id(id_salt).with("open_state");
    let mut is_open = ui
        .ctx()
        .data_mut(|d| d.get_temp::<bool>(state_id).unwrap_or(false));

    let height = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());

    let bg = if resp.is_pointer_button_down_on() {
        if is_dark {
            Color32::from_rgb(42, 42, 42)
        } else {
            Color32::from_rgb(242, 242, 242)
        }
    } else if resp.hovered() || is_open {
        if is_dark {
            Color32::from_rgb(60, 60, 60)
        } else {
            Color32::from_rgb(246, 246, 246)
        }
    } else if is_dark {
        Color32::from_rgb(53, 53, 53)
    } else {
        Color32::from_rgb(255, 255, 255)
    };

    let border_color = if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 18)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );

    let bottom_line = if is_open {
        palette.accent
    } else if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    };
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x + 5.0, rect.max.y - 0.5),
            egui::pos2(rect.max.x - 5.0, rect.max.y - 0.5),
        ],
        Stroke::new(if is_open { 1.5 } else { 1.0 }, bottom_line),
    );

    ui.painter().text(
        egui::pos2(rect.min.x + 12.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        selected_text,
        egui::FontId::proportional(13.0),
        palette.text_primary,
    );

    draw_fluent_glyph(
        ui.painter(),
        egui::pos2(rect.max.x - 14.0, rect.center().y),
        if is_open { "\u{E70E}" } else { "\u{E70D}" },
        10.5,
        palette.text_secondary,
    );

    if resp.clicked() {
        is_open = !is_open;
    }

    let mut changed = false;

    if is_open {
        let item_h = 32.0;
        let pad = 4.0;
        let menu_h = options.len() as f32 * item_h
            + (options.len().saturating_sub(1)) as f32 * 2.0
            + pad * 2.0;
        let menu_pos = egui::pos2(rect.min.x, rect.max.y + 4.0);
        let menu_rect = egui::Rect::from_min_size(menu_pos, Vec2::new(width, menu_h));

        let clicked_outside = ui.input(|i| {
            i.pointer.any_pressed()
                && !i
                    .pointer
                    .interact_pos()
                    .map(|p| menu_rect.contains(p) || rect.contains(p))
                    .unwrap_or(false)
        });
        let esc_pressed = ui.input(|i| i.key_pressed(egui::Key::Escape));

        if clicked_outside || esc_pressed {
            is_open = false;
        } else {
            egui::Area::new(state_id.with("flyout_area"))
                .order(egui::Order::Foreground)
                .fixed_pos(menu_pos)
                .show(ui.ctx(), |ui| {
                    for (expand, alpha) in [(6.0, 14), (3.0, 24), (1.0, 35)] {
                        ui.painter().rect_filled(
                            menu_rect.expand(expand).translate(Vec2::new(0.0, 2.0)),
                            CornerRadius::same(9),
                            Color32::from_rgba_unmultiplied(0, 0, 0, alpha),
                        );
                    }

                    Frame::new()
                        .fill(palette.flyout_bg)
                        .stroke(Stroke::new(1.0, palette.flyout_border))
                        .corner_radius(CornerRadius::same(8))
                        .inner_margin(Margin::same(pad as i8))
                        .show(ui, |ui| {
                            ui.set_width(width - pad * 2.0);
                            ui.spacing_mut().item_spacing = Vec2::new(0.0, 2.0);

                            for (val, label) in options {
                                let is_selected = *current_value == *val;
                                let (item_rect, item_resp) = ui.allocate_exact_size(
                                    Vec2::new(ui.available_width(), item_h),
                                    egui::Sense::click(),
                                );

                                let item_bg = if is_selected {
                                    palette.item_selected
                                } else if item_resp.hovered() {
                                    palette.item_hover
                                } else {
                                    Color32::TRANSPARENT
                                };
                                ui.painter()
                                    .rect_filled(item_rect, CornerRadius::same(5), item_bg);

                                if is_selected {
                                    let pill = egui::Rect::from_center_size(
                                        egui::pos2(item_rect.min.x + 3.5, item_rect.center().y),
                                        Vec2::new(3.0, 16.0),
                                    );
                                    ui.painter().rect_filled(
                                        pill,
                                        CornerRadius::same(2),
                                        palette.accent,
                                    );
                                }

                                ui.painter().text(
                                    egui::pos2(item_rect.min.x + 13.0, item_rect.center().y),
                                    egui::Align2::LEFT_CENTER,
                                    *label,
                                    egui::FontId::proportional(13.0),
                                    palette.text_primary,
                                );

                                if item_resp.clicked() {
                                    if *current_value != *val {
                                        *current_value = *val;
                                        changed = true;
                                    }
                                    is_open = false;
                                }
                            }
                        });
                });
        }
    }

    ui.ctx().data_mut(|d| d.insert_temp(state_id, is_open));
    changed
}

/// Нативное числовое поле WinUI 3 NumberBox с кнопками ⌃ / ⌄ справа
fn winui_numberbox(
    ui: &mut egui::Ui,
    id_salt: &str,
    value: &mut f32,
    min: f32,
    max: f32,
    step: f32,
    suffix: &str,
    palette: &WinUiPalette,
) -> bool {
    let is_dark = ui.ctx().style().visuals.dark_mode;
    let width = 96.0;
    let height = 32.0;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

    let bg = if is_dark {
        Color32::from_rgb(53, 53, 53)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    let border_color = if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 18)
    };
    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );
    let bottom_line = if resp.hovered() {
        palette.accent
    } else if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    };
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x + 5.0, rect.max.y - 0.5),
            egui::pos2(rect.max.x - 5.0, rect.max.y - 0.5),
        ],
        Stroke::new(1.0, bottom_line),
    );
    ui.painter().text(
        egui::pos2(rect.min.x + 10.0, rect.center().y),
        egui::Align2::LEFT_CENTER,
        format!("{:.0}{}", *value, suffix),
        egui::FontId::proportional(13.0),
        palette.text_primary,
    );
    let spin_w = 24.0;
    let up_rect = egui::Rect::from_min_size(
        egui::pos2(rect.max.x - spin_w - 2.0, rect.min.y + 2.0),
        Vec2::new(spin_w, (height - 4.0) * 0.5),
    );
    let down_rect = egui::Rect::from_min_size(
        egui::pos2(rect.max.x - spin_w - 2.0, rect.center().y),
        Vec2::new(spin_w, (height - 4.0) * 0.5),
    );
    let base_id = ui.make_persistent_id(id_salt);
    let up_resp = ui.interact(up_rect, base_id.with("up"), egui::Sense::click());
    let down_resp = ui.interact(down_rect, base_id.with("down"), egui::Sense::click());
    if up_resp.hovered() {
        ui.painter()
            .rect_filled(up_rect, CornerRadius::same(3), palette.item_hover);
    }
    if down_resp.hovered() {
        ui.painter()
            .rect_filled(down_rect, CornerRadius::same(3), palette.item_hover);
    }
    draw_fluent_glyph(
        ui.painter(),
        up_rect.center(),
        "\u{E70E}",
        8.5,
        palette.text_secondary,
    );
    draw_fluent_glyph(
        ui.painter(),
        down_rect.center(),
        "\u{E70D}",
        8.5,
        palette.text_secondary,
    );
    let mut changed = false;
    if up_resp.clicked() {
        let next = (*value + step).clamp(min, max);
        if (next - *value).abs() > f32::EPSILON {
            *value = next;
            changed = true;
        }
    }
    if down_resp.clicked() {
        let next = (*value - step).clamp(min, max);
        if (next - *value).abs() > f32::EPSILON {
            *value = next;
            changed = true;
        }
    }
    changed
}
/// Нативный флажок WinUI 3 CheckBox
fn winui_checkbox(
    ui: &mut egui::Ui,
    checked: &mut bool,
    label: &str,
    palette: &WinUiPalette,
) -> bool {
    let is_dark = ui.ctx().style().visuals.dark_mode;
    let text_galley = ui.painter().layout_no_wrap(
        label.to_owned(),
        egui::FontId::proportional(13.0),
        palette.text_primary,
    );
    let box_size = 18.0;
    let total_w = box_size + 8.0 + text_galley.size().x;
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(total_w, 24.0), egui::Sense::click());
    let box_rect = egui::Rect::from_center_size(
        egui::pos2(rect.min.x + box_size * 0.5, rect.center().y),
        Vec2::splat(box_size),
    );
    if *checked {
        ui.painter()
            .rect_filled(box_rect, CornerRadius::same(4), palette.accent);
        draw_fluent_glyph(
            ui.painter(),
            box_rect.center(),
            "\u{E73E}",
            11.0,
            palette.accent_text,
        );
    } else {
        let fill = if resp.hovered() {
            palette.item_hover
        } else if is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 8)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 6)
        };
        let border = if resp.hovered() {
            palette.text_primary
        } else {
            palette.text_secondary
        };
        ui.painter().rect(
            box_rect,
            CornerRadius::same(4),
            fill,
            Stroke::new(1.2, border),
            egui::StrokeKind::Inside,
        );
    }
    ui.painter().galley(
        egui::pos2(
            box_rect.max.x + 8.0,
            rect.center().y - text_galley.size().y * 0.5,
        ),
        text_galley,
        palette.text_primary,
    );
    if resp.clicked() {
        *checked = !*checked;
        return true;
    }
    false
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
fn draw_fluent_glyph(
    painter: &egui::Painter,
    center: egui::Pos2,
    glyph: &str,
    size: f32,
    color: Color32,
) {
    painter.text(
        center,
        egui::Align2::CENTER_CENTER,
        glyph,
        egui::FontId::new(size, egui::FontFamily::Name("fluent".into())),
        color,
    );
}
fn paint_winui_gear(painter: &egui::Painter, center: egui::Pos2, _radius: f32, color: Color32) {
    draw_fluent_glyph(painter, center, "\u{E713}", 15.0, color);
}
fn paint_palette_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    draw_fluent_glyph(painter, center, "\u{E790}", 18.0, color);
}
fn paint_dock_icon(painter: &egui::Painter, center: egui::Pos2, color: Color32) {
    draw_fluent_glyph(painter, center, "\u{E90E}", 18.0, color);
}
fn paint_chevron(painter: &egui::Painter, center: egui::Pos2, expanded: bool, color: Color32) {
    let glyph = if expanded { "\u{E70E}" } else { "\u{E70D}" };
    draw_fluent_glyph(painter, center, glyph, 12.0, color);
}
/// Позволяет менять размер безрамочного окна захватом курсора за любой край или угол
fn handle_frameless_window_resize(ctx: &egui::Context) {
    use egui::viewport::{ResizeDirection, ViewportCommand};
    let is_maximized = get_settings_hwnd()
        .map(|h| unsafe { IsZoomed(windows::Win32::Foundation::HWND(h as *mut _)).as_bool() })
        .unwrap_or(false);
    if is_maximized {
        return;
    }
    let Some(pos) = ctx.input(|i| i.pointer.hover_pos()) else {
        return;
    };
    let rect = ctx.screen_rect();
    let border = 6.0;
    let left = pos.x <= rect.min.x + border;
    let right = pos.x >= rect.max.x - border;
    let top = pos.y <= rect.min.y + border;
    let bottom = pos.y >= rect.max.y - border;
    let dir = match (left, right, top, bottom) {
        (true, false, true, false) => Some(ResizeDirection::NorthWest),
        (false, true, true, false) => Some(ResizeDirection::NorthEast),
        (true, false, false, true) => Some(ResizeDirection::SouthWest),
        (false, true, false, true) => Some(ResizeDirection::SouthEast),
        (true, false, false, false) => Some(ResizeDirection::West),
        (false, true, false, false) => Some(ResizeDirection::East),
        (false, false, true, false) => Some(ResizeDirection::North),
        (false, false, false, true) => Some(ResizeDirection::South),
        _ => None,
    };
    if let Some(direction) = dir {
        let cursor = match direction {
            ResizeDirection::North | ResizeDirection::South => egui::CursorIcon::ResizeVertical,
            ResizeDirection::East | ResizeDirection::West => egui::CursorIcon::ResizeHorizontal,
            ResizeDirection::NorthWest | ResizeDirection::SouthEast => egui::CursorIcon::ResizeNwSe,
            ResizeDirection::NorthEast | ResizeDirection::SouthWest => egui::CursorIcon::ResizeNeSw,
        };
        ctx.set_cursor_icon(cursor);
        if ctx.input(|i| i.pointer.primary_pressed()) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(direction));
        }
    }
}
fn get_settings_hwnd() -> Option<isize> {
    unsafe {
        let title: Vec<u16> = "Stack Icons — Менеджер стеков"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let hwnd = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())).ok()?;
        if hwnd.is_invalid() {
            None
        } else {
            Some(hwnd.0 as isize)
        }
    }
}
/// Принудительно устанавливает иконку из вшитого app.ico для панели задач Windows
fn apply_exe_icon_to_taskbar() -> bool {
    let ico_bytes = include_bytes!("../assets/app.ico");
    unsafe {
        let title: Vec<u16> = "Stack Icons — Менеджер стеков"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        let Ok(hwnd) = FindWindowW(PCWSTR::null(), PCWSTR(title.as_ptr())) else {
            return false;
        };
        if hwnd.is_invalid() {
            return false;
        }
        let offset_big =
            LookupIconIdFromDirectoryEx(ico_bytes.as_ptr(), true, 48, 48, LR_DEFAULTCOLOR);
        if offset_big > 0 && (offset_big as usize) < ico_bytes.len() {
            let slice = &ico_bytes[offset_big as usize..];
            if let Ok(hicon_big) =
                CreateIconFromResourceEx(slice, true, 0x00030000, 48, 48, LR_DEFAULTCOLOR)
            {
                if !hicon_big.is_invalid() {
                    SendMessageW(
                        hwnd,
                        WM_SETICON,
                        WPARAM(ICON_BIG as usize),
                        LPARAM(hicon_big.0 as isize),
                    );
                }
            }
        }
        let offset_small =
            LookupIconIdFromDirectoryEx(ico_bytes.as_ptr(), true, 16, 16, LR_DEFAULTCOLOR);
        if offset_small > 0 && (offset_small as usize) < ico_bytes.len() {
            let slice = &ico_bytes[offset_small as usize..];
            if let Ok(hicon_small) =
                CreateIconFromResourceEx(slice, true, 0x00030000, 16, 16, LR_DEFAULTCOLOR)
            {
                if !hicon_small.is_invalid() {
                    SendMessageW(
                        hwnd,
                        WM_SETICON,
                        WPARAM(ICON_SMALL as usize),
                        LPARAM(hicon_small.0 as isize),
                    );
                }
            }
        }
        true
    }
}
/// Нативное текстовое поле WinUI 3 TextBox (высота 32 px + нижняя акцентная полоска при фокусе)
fn winui_textbox(ui: &mut egui::Ui, text: &mut String, width: f32, palette: &WinUiPalette) -> bool {
    let is_dark = ui.ctx().style().visuals.dark_mode;
    let height = 32.0;
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::hover());

    let bg = if is_dark {
        Color32::from_rgb(53, 53, 53)
    } else {
        Color32::from_rgb(255, 255, 255)
    };
    let border_color = if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 16)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 18)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        Stroke::new(1.0, border_color),
        egui::StrokeKind::Inside,
    );

    let inner = rect.shrink2(Vec2::new(10.0, 6.0));
    let mut child = ui.new_child(egui::UiBuilder::new().max_rect(inner));
    let resp = child.add(
        egui::TextEdit::singleline(text)
            .frame(false)
            .font(egui::FontId::proportional(13.0))
            .text_color(palette.text_primary)
            .desired_width(inner.width()),
    );

    // Нижняя линия WinUI 3 (подсвечивается акцентным цветом при фокусе)
    let bottom_color = if resp.has_focus() {
        palette.accent
    } else if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    };
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x + 5.0, rect.max.y - 0.5),
            egui::pos2(rect.max.x - 5.0, rect.max.y - 0.5),
        ],
        Stroke::new(if resp.has_focus() { 1.5 } else { 1.0 }, bottom_color),
    );

    resp.changed()
}

/// Нативная кнопка WinUI 3 (StandardButton или AccentButton с опциональным глифом Fluent)
fn winui_button(
    ui: &mut egui::Ui,
    label: &str,
    glyph: Option<&str>,
    accent: bool,
    palette: &WinUiPalette,
) -> bool {
    let is_dark = ui.ctx().style().visuals.dark_mode;
    let font = egui::FontId::proportional(13.0);
    let text_color = if accent {
        palette.accent_text
    } else {
        palette.text_primary
    };

    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_color);
    let glyph_w = if glyph.is_some() { 20.0 } else { 0.0 };
    let width = galley.size().x + glyph_w + 28.0;
    let height = 32.0;

    let (rect, resp) = ui.allocate_exact_size(Vec2::new(width, height), egui::Sense::click());

    let bg = if accent {
        if resp.is_pointer_button_down_on() {
            palette.accent.gamma_multiply(0.85)
        } else if resp.hovered() {
            palette.accent.gamma_multiply(0.93)
        } else {
            palette.accent
        }
    } else if resp.is_pointer_button_down_on() {
        if is_dark {
            Color32::from_rgb(42, 42, 42)
        } else {
            Color32::from_rgb(242, 242, 242)
        }
    } else if resp.hovered() {
        if is_dark {
            Color32::from_rgb(60, 60, 60)
        } else {
            Color32::from_rgb(246, 246, 246)
        }
    } else if is_dark {
        Color32::from_rgb(53, 53, 53)
    } else {
        Color32::from_rgb(255, 255, 255)
    };

    let border = if accent {
        Stroke::NONE
    } else {
        let c = if is_dark {
            Color32::from_rgba_unmultiplied(255, 255, 255, 16)
        } else {
            Color32::from_rgba_unmultiplied(0, 0, 0, 18)
        };
        Stroke::new(1.0, c)
    };

    ui.painter().rect(
        rect,
        CornerRadius::same(5),
        bg,
        border,
        egui::StrokeKind::Inside,
    );

    // Нижний блик Elevation border
    let bottom_line = if accent {
        Color32::from_rgba_unmultiplied(0, 0, 0, 55)
    } else if is_dark {
        Color32::from_rgba_unmultiplied(255, 255, 255, 32)
    } else {
        Color32::from_rgba_unmultiplied(0, 0, 0, 42)
    };
    ui.painter().line_segment(
        [
            egui::pos2(rect.min.x + 5.0, rect.max.y - 0.5),
            egui::pos2(rect.max.x - 5.0, rect.max.y - 0.5),
        ],
        Stroke::new(1.0, bottom_line),
    );

    let content_w = galley.size().x + glyph_w;
    let mut cur_x = rect.center().x - content_w * 0.5;

    if let Some(g) = glyph {
        draw_fluent_glyph(
            ui.painter(),
            egui::pos2(cur_x + 6.0, rect.center().y),
            g,
            12.0,
            text_color,
        );
        cur_x += glyph_w;
    }

    ui.painter().galley(
        egui::pos2(cur_x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    resp.clicked()
}
/// Нативный HyperlinkButton из WinUI 3 (текст акцентного цвета + мягкая подложка при наведении)
fn winui_hyperlink_button(
    ui: &mut egui::Ui,
    label: &str,
    url: &str,
    font_size: f32,
    palette: &WinUiPalette,
) {
    let font = egui::FontId::proportional(font_size);
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, palette.accent);
    let pad = Vec2::new(6.0, 2.0);
    let size = galley.size() + pad * 2.0;

    let (rect, resp) = ui.allocate_exact_size(size, egui::Sense::click());

    if resp.is_pointer_button_down_on() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), palette.item_selected);
    } else if resp.hovered() {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(4), palette.item_hover);
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }

    let text_color = if resp.is_pointer_button_down_on() {
        palette.accent.gamma_multiply(0.8)
    } else {
        palette.accent
    };

    ui.painter().galley(
        egui::pos2(rect.min.x + pad.x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    if resp.clicked() {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
    resp.on_hover_text(url);
}
