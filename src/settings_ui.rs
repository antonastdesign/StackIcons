use windows::Win32::UI::WindowsAndMessaging::{
    CreateIconFromResourceEx, FindWindowW, GetWindowLongPtrW, LookupIconIdFromDirectoryEx,
    SendMessageW, SetWindowLongPtrW, SetWindowPos, GWL_STYLE, ICON_BIG, ICON_SMALL,
    LR_DEFAULTCOLOR, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SWP_NOZORDER,
    WM_SETICON, WS_SYSMENU,
};
use crate::autostart::{ensure_user_icons_dir, is_dock_autostart_enabled, set_dock_autostart};
use crate::config::{AppConfig, DisplayMode, DockPosition, StackProfile, ThemeSetting};
use crate::desktop_icons::{move_stacks_to_dock, restore_stacks_to_desktop};
use crate::icons::IconCache;
use crate::shortcut::{
    create_or_update_shortcut, shortcut_path_in_dock_storage, shortcut_path_on_desktop,
};
use crate::theme_winui::{
    apply_theme_preference, apply_winui_backdrop, BackdropMaterial, WinUiPalette,
};
use egui::{Color32, CornerRadius, Frame, Margin, RichText, Stroke, Vec2};
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};
use windows::core::PCWSTR;
use windows::Win32::Foundation::{LPARAM, WPARAM};


pub struct SettingsApp {
    config: AppConfig,
    selected_idx: Option<usize>,
    icon_cache: IconCache,
    status_message: Option<(String, bool)>,
    last_dark_state: Option<bool>,
    dock_autostart: bool,
    show_about: bool,
    taskbar_icon_applied: bool,
}

impl SettingsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        let selected_idx = if config.stacks.is_empty() {
            None
        } else {
            Some(0)
        };
        Self {
            config,
            selected_idx,
            icon_cache: IconCache::default(),
            status_message: None,
            last_dark_state: None,
            dock_autostart: is_dock_autostart_enabled(),
            show_about: false,
            taskbar_icon_applied: false,
        }
    }

    fn save_quietly(&mut self) {
        if let Err(e) = self.config.save() {
            self.status_message = Some((format!("Ошибка сохранения: {}", e), true));
        }
    }

    fn sync_stack_shortcut(&self, profile: &StackProfile) -> anyhow::Result<()> {
        if self.config.dock_mode {
            let path = shortcut_path_in_dock_storage(profile);
            create_or_update_shortcut(profile, &path)
        } else {
            let path = shortcut_path_on_desktop(profile)?;
            create_or_update_shortcut(profile, &path)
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

        if !self.taskbar_icon_applied {
            if apply_exe_icon_to_taskbar() {
                self.taskbar_icon_applied = true;
            }
        }

                let is_dark = ctx.style().visuals.dark_mode;
        if self.last_dark_state != Some(is_dark) {
            self.last_dark_state = Some(is_dark);
            crate::theme_winui::apply_winui_visuals(ctx);
            if let Some(hwnd) = get_settings_hwnd() {
                unsafe {
                    let h = windows::Win32::Foundation::HWND(hwnd as *mut _);
                    let style = GetWindowLongPtrW(h, GWL_STYLE);
                    SetWindowLongPtrW(h, GWL_STYLE, style & !(WS_SYSMENU.0 as isize));
                    let _ = SetWindowPos(
                        h,
                        None,
                        0,
                        0,
                        0,
                        0,
                        SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
                    );
                }
                apply_winui_backdrop(hwnd, is_dark, BackdropMaterial::Mica);
                ctx.request_repaint();
            }
        }



        let palette = WinUiPalette::from_dark_mode(is_dark);
        let exe_path = std::env::current_exe().unwrap_or_default();

                // Бесшовная верхняя шапка окна в стиле WinUI 3 (ExtendsContentIntoTitleBar)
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

                // Кнопки управления окном в правом верхнем углу (ширина каждой 46 px, как в Windows 11)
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

                // Зона перетаскивания окна (вся шапка левее кнопок)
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
                if drag_resp.double_clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }

                // Иконка и название приложения слева
                let icon_rect = egui::Rect::from_center_size(
                    egui::pos2(titlebar_rect.min.x + 10.0, titlebar_rect.center().y),
                    Vec2::splat(16.0),
                );
                if let Some(tex) =
                    self.icon_cache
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

                // 1. Кнопка «Свернуть» (—)
                let min_resp = ui.interact(
                    min_rect,
                    ui.id().with("caption_min"),
                    egui::Sense::click(),
                );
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

                // 2. Кнопка «Развернуть / Восстановить» (▢)
                let max_resp = ui.interact(
                    max_rect,
                    ui.id().with("caption_max"),
                    egui::Sense::click(),
                );
                if max_resp.hovered() {
                    ui.painter()
                        .rect_filled(max_rect, CornerRadius::ZERO, palette.item_hover);
                }
                let mc = max_rect.center();
                ui.painter().rect_stroke(
                    egui::Rect::from_center_size(mc, Vec2::splat(9.5)),
                    CornerRadius::same(1),
                    Stroke::new(1.1, palette.text_primary),
                    egui::StrokeKind::Inside,
                );
                if max_resp.clicked() {
                    let is_max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
                    ctx.send_viewport_cmd(egui::ViewportCommand::Maximized(!is_max));
                }

                // 3. Кнопка «Закрыть» (✕)
                let close_resp = ui.interact(
                    close_rect,
                    ui.id().with("caption_close"),
                    egui::Sense::click(),
                );
                let close_fg = if close_resp.hovered() {
                    ui.painter().rect_filled(
                        close_rect,
                        CornerRadius::ZERO,
                        Color32::from_rgb(196, 43, 28), // Фирменный красный #C42B1C Windows 11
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


        // Нижняя панель управления: Док, Отступ, Автозапуск и Тема
        egui::TopBottomPanel::bottom("winui_bottom_bar")
            .show_separator_line(false)
            .frame(
                Frame::new()
                    .fill(palette.nav_bg)
                    .stroke(Stroke::NONE)
                    .inner_margin(Margin::symmetric(16, 10)),
            )
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let mut dock_enabled = self.config.dock_mode;
                    if winui_toggle_switch(ui, &mut dock_enabled, &palette) {
                        if dock_enabled {
                            match move_stacks_to_dock(&mut self.config) {
                                Ok(_) => {
                                    self.launch_dock_process();
                                    self.status_message = Some((
                                        "Стеки собраны в Док, координаты на столе сохранены".into(),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    self.status_message =
                                        Some((format!("Ошибка перевода в Док: {}", e), true));
                                }
                            }
                        } else {
                            if self.dock_autostart {
                                let _ = set_dock_autostart(false);
                                self.dock_autostart = false;
                            }
                            match restore_stacks_to_desktop(&mut self.config) {
                                Ok(_) => {
                                    self.status_message = Some((
                                        "Ярлыки возвращены на рабочий стол на прежние места".into(),
                                        false,
                                    ));
                                }
                                Err(e) => {
                                    self.status_message = Some((
                                        format!("Ошибка возврата на рабочий стол: {}", e),
                                        true,
                                    ));
                                }
                            }
                        }
                    }

                    ui.label(
                        RichText::new("Собрать все стеки в Док")
                            .color(palette.text_primary)
                            .strong(),
                    );

                    if self.config.dock_mode {
                        ui.add_space(8.0);
                        let pos_label = match self.config.dock_position {
                            DockPosition::Bottom => "Снизу",
                            DockPosition::Top => "Сверху",
                            DockPosition::Left => "Слева",
                            DockPosition::Right => "Справа",
                        };
                        let mut pos_changed = false;
                        egui::ComboBox::from_id_salt("dock_pos_combo")
                            .selected_text(pos_label)
                            .width(82.0)
                            .show_ui(ui, |ui| {
                                pos_changed |= ui
                                    .selectable_value(
                                        &mut self.config.dock_position,
                                        DockPosition::Bottom,
                                        "Снизу",
                                    )
                                    .changed();
                                pos_changed |= ui
                                    .selectable_value(
                                        &mut self.config.dock_position,
                                        DockPosition::Top,
                                        "Сверху",
                                    )
                                    .changed();
                                pos_changed |= ui
                                    .selectable_value(
                                        &mut self.config.dock_position,
                                        DockPosition::Left,
                                        "Слева",
                                    )
                                    .changed();
                                pos_changed |= ui
                                    .selectable_value(
                                        &mut self.config.dock_position,
                                        DockPosition::Right,
                                        "Справа",
                                    )
                                    .changed();
                            });
                        if pos_changed {
                            self.save_quietly();
                        }

                        ui.add_space(8.0);
                        ui.label(RichText::new("Отступ:").color(palette.text_secondary));
                        if ui
                            .add(
                                egui::DragValue::new(&mut self.config.dock_margin)
                                    .range(6.0..=200.0)
                                    .suffix(" px"),
                            )
                            .changed()
                        {
                            self.save_quietly();
                        }

                        ui.add_space(8.0);
                        if ui
                            .checkbox(&mut self.dock_autostart, "Автозапуск Дока")
                            .changed()
                        {
                            if let Err(e) = set_dock_autostart(self.dock_autostart) {
                                self.dock_autostart = !self.dock_autostart;
                                self.status_message =
                                    Some((format!("Ошибка автозапуска: {}", e), true));
                            }
                        }
                    }

                    // Справа: выбор темы
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let theme_label = match self.config.theme {
ThemeSetting::System => "Как в системе",
ThemeSetting::Light => "Светлая",
ThemeSetting::Dark => "Тёмная",
};
let mut theme_changed = false;
egui::ComboBox::from_id_salt("theme_combo")
.selected_text(theme_label)
.width(120.0)
.show_ui(ui, |ui| {
theme_changed |= ui
.selectable_value(
&mut self.config.theme,
ThemeSetting::System,
"Как в системе",
)
.changed();
theme_changed |= ui
.selectable_value(
&mut self.config.theme,
ThemeSetting::Light,
"Светлая",
)
.changed();
theme_changed |= ui
.selectable_value(
&mut self.config.theme,
ThemeSetting::Dark,
"Тёмная",
)
.changed();
});
if theme_changed {
apply_theme_preference(ctx, self.config.theme);
self.save_quietly();
}
ui.label(RichText::new("Тема:").color(palette.text_secondary));
});
});
});
// Левая панель навигации (NavigationView)
egui::SidePanel::left("winui_nav_panel")
.exact_width(250.0)
.resizable(false)
.show_separator_line(false)
.frame(
Frame::new()
.fill(palette.nav_bg)
.stroke(Stroke::NONE)
.inner_margin(Margin::same(12)),
)
.show(ctx, |ui| {
ui.label(
RichText::new("Мои стеки")
.size(11.0)
.strong()
.color(palette.text_secondary),
);
ui.add_space(6.0);
let add_btn = egui::Button::new(
RichText::new("+  Создать новый стек")
.color(palette.accent_text)
.strong(),
)
.fill(palette.accent)
.stroke(Stroke::NONE)
.corner_radius(CornerRadius::same(6))
.min_size(Vec2::new(ui.available_width(), 34.0));
if ui.add(add_btn).clicked() {
if let Some(folder) = rfd::FileDialog::new()
.set_title("Выберите папку для нового стека")
.pick_folder()
{
let name = folder
.file_name()
.and_then(|n| n.to_str())
.unwrap_or("Новый стек")
.to_string();
let ts = SystemTime::now()
.duration_since(UNIX_EPOCH)
.map(|d| d.as_millis())
.unwrap_or(0);
let id = format!("stack_{}", ts);
let profile = StackProfile::new(id, name, folder);
self.config.stacks.push(profile);
self.selected_idx = Some(self.config.stacks.len() - 1);
self.save_quietly();
self.status_message = Some((
"Новый стек создан. Нажмите «Создать / обновить ярлык на рабочем столе»".into(),
false,
));
}
}
ui.add_space(10.0);
let mut delete_idx: Option<usize> = None;
let list_height = (ui.available_height() - 44.0).max(120.0);
egui::ScrollArea::vertical()
.max_height(list_height)
.show(ui, |ui| {
for i in 0..self.config.stacks.len() {
let is_selected = self.selected_idx == Some(i);
let stack_name = self.config.stacks[i].name.clone();
let icon_tex = self.icon_cache.get_or_load_custom_icon(
ctx,
self.config.stacks[i].icon_path.as_ref(),
self.config.stacks[i].icon_index,
&exe_path,
);
let row_height = 38.0;
let (rect, resp) = ui.allocate_exact_size(
Vec2::new(ui.available_width(), row_height),
egui::Sense::click(),
);
let bg = if is_selected {
palette.item_selected
} else if resp.hovered() {
palette.item_hover
} else {
Color32::TRANSPARENT
};
ui.painter().rect_filled(rect, CornerRadius::same(6), bg);
if is_selected {
let pill = egui::Rect::from_center_size(
egui::pos2(rect.min.x + 3.5, rect.center().y),
Vec2::new(3.0, 16.0),
);
ui.painter()
.rect_filled(pill, CornerRadius::same(2), palette.accent);
}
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
let text_pos = egui::pos2(rect.min.x + 40.0, rect.center().y);
ui.painter().text(
text_pos,
egui::Align2::LEFT_CENTER,
&stack_name,
egui::FontId::proportional(13.5),
palette.text_primary,
);
let del_rect = egui::Rect::from_center_size(
egui::pos2(rect.max.x - 16.0, rect.center().y),
Vec2::splat(22.0),
);
let del_hovered = ui.rect_contains_pointer(del_rect);
if resp.hovered() || del_hovered {
if del_hovered {
ui.painter().rect_filled(
del_rect,
CornerRadius::same(4),
Color32::from_rgba_unmultiplied(220, 53, 69, 45),
);
}
ui.painter().text(
del_rect.center(),
egui::Align2::CENTER_CENTER,
"×",
egui::FontId::proportional(16.0),
if del_hovered {
Color32::from_rgb(235, 87, 87)
} else {
palette.text_secondary
},
);
}
if resp.clicked() {
if del_hovered {
delete_idx = Some(i);
} else {
self.selected_idx = Some(i);
}
}
}
});
if let Some(idx) = delete_idx {
let removed = self.config.stacks.remove(idx);
if let Ok(p) = shortcut_path_on_desktop(&removed) {
let _ = std::fs::remove_file(p);
}
let storage_p = shortcut_path_in_dock_storage(&removed);
let _ = std::fs::remove_file(storage_p);
self.config.desktop_positions.remove(&removed.id);
self.selected_idx = if self.config.stacks.is_empty() {
None
} else {
Some(idx.min(self.config.stacks.len() - 1))
};
self.save_quietly();
}
// Кнопка «О программе» внизу боковой панели навигации
ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
let about_btn = egui::Button::new(
RichText::new("ℹ  О программе").color(palette.text_primary),
)
.fill(Color32::TRANSPARENT)
.stroke(Stroke::NONE)
.min_size(Vec2::new(ui.available_width(), 32.0));
if ui.add(about_btn).clicked() {
self.show_about = true;
}
});
});
// Модальное окно «О программе» в стиле WinUI 3 ContentDialog
if self.show_about {
let screen_rect = ctx.screen_rect();
egui::Area::new(egui::Id::new("about_smoke_bg"))
.order(egui::Order::Middle)
.fixed_pos(screen_rect.min)
.show(ctx, |ui| {
let (_, resp) =
ui.allocate_exact_size(screen_rect.size(), egui::Sense::click());
ui.painter().rect_filled(
screen_rect,
CornerRadius::ZERO,
Color32::from_rgba_unmultiplied(0, 0, 0, 110),
);
if resp.clicked() {
self.show_about = false;
}
});
let about_bg = if is_dark {
Color32::from_rgb(44, 44, 44)
} else {
Color32::from_rgb(252, 252, 252)
};
egui::Window::new("О программе")
.order(egui::Order::Foreground)
.title_bar(false)
.collapsible(false)
.resizable(false)
.anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
.fixed_size(Vec2::new(430.0, 385.0))
.frame(
Frame::new()
.fill(about_bg)
.stroke(Stroke::new(1.0, palette.flyout_border))
.corner_radius(CornerRadius::same(12))
.inner_margin(Margin::same(22)),
)
.show(ctx, |ui| {
ui.label(
RichText::new("О программе")
.size(15.0)
.strong()
.color(palette.text_secondary),
);
ui.add_space(12.0);
ui.horizontal(|ui| {
let (icon_box, _) =
ui.allocate_exact_size(Vec2::splat(56.0), egui::Sense::hover());
if let Some(tex) =
self.icon_cache
.get_or_load_custom_icon(ctx, None, 0, &exe_path)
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
.size(20.0)
.strong()
.color(palette.text_primary),
);
ui.label(
RichText::new(format!(
"Версия {} 64-bit 2026 г.",
env!("CARGO_PKG_VERSION")
))
.size(12.5)
.color(palette.accent),
);
});
});
ui.add_space(12.0);
ui.separator();
ui.add_space(8.0);
ui.label(
RichText::new("Современный менеджер иконок рабочего стола и док-панель на Windows.")
.size(12.5)
.color(palette.text_secondary),
);
ui.add_space(10.0);
ui.label(
RichText::new("Авторы проекта:")
.size(12.5)
.strong()
.color(palette.text_primary),
);
ui.add_space(4.0);
ui.horizontal(|ui| {
ui.spacing_mut().item_spacing.x = 4.0;
ui.hyperlink_to(
RichText::new("Антон Астафуров")
.size(12.5)
.color(palette.accent),
"vk.ru",
);
ui.label(
RichText::new("— доработка, дизайн и тестирование")
.size(12.5)
.color(palette.text_primary),
);
});
ui.label(
RichText::new("ИИ-ассистент Google — архитектура и разработка на Rust")
.size(12.5)
.color(palette.text_primary),
);
ui.add_space(6.0);
ui.label(
RichText::new("Вдохновлено оригинальной программой Standalone Stack 2")
.size(11.5)
.italics()
.color(palette.text_secondary),
);
ui.add_space(8.0);
ui.label(
RichText::new("Лицензия: Freeware (бесплатно для личного использования).")
.size(11.5)
.color(palette.text_secondary),
);
ui.horizontal(|ui| {
ui.spacing_mut().item_spacing.x = 4.0;
ui.label(
RichText::new("Исходный код программы доступен на")
.size(11.5)
.color(palette.text_secondary),
);
ui.hyperlink_to(
RichText::new("GitHub").size(11.5).color(palette.accent),
"github.com",
);
});
ui.add_space(6.0);
ui.horizontal(|ui| {
ui.spacing_mut().item_spacing.x = 4.0;
ui.label(
RichText::new("Больше информации")
.size(11.5)
.color(palette.text_secondary),
);
ui.hyperlink_to(
RichText::new("ВКонтакте").size(11.5).color(palette.accent),
"vk.ru",
);
ui.label(RichText::new("и").size(11.5).color(palette.text_secondary));
ui.hyperlink_to(
RichText::new("Reddit").size(11.5).color(palette.accent),
"reddit.com",
);
});
ui.add_space(14.0);
ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
let close_btn = egui::Button::new(
RichText::new("Закрыть")
.color(palette.accent_text)
.strong(),
)
.fill(palette.accent)
.stroke(Stroke::NONE)
.min_size(Vec2::new(100.0, 30.0));
if ui.add(close_btn).clicked() {
self.show_about = false;
}
});
});
}
        // Правая рабочая область (LayerOnMicaBaseAlt со скруглением сверху слева)
        egui::CentralPanel::default()
            .frame(
                Frame::new()
                    .fill(palette.content_bg)
                    .stroke(Stroke::NONE)
                    .corner_radius(CornerRadius {
                        nw: 8,
                        ne: 0,
                        sw: 0,
                        se: 0,
                    })
                    .inner_margin(Margin::same(22)),
            )
            .show(ctx, |ui| {

let Some(idx) = self.selected_idx else {
ui.centered_and_justified(|ui| {
ui.label(
RichText::new("Создайте первый стек слева, чтобы начать")
.size(15.0)
.color(palette.text_secondary),
);
});
return;
};
let mut changed = false;
let stack_title = self.config.stacks[idx].name.clone();
ui.label(
RichText::new(format!("Настройка стека: «{}»", stack_title))
.size(20.0)
.strong()
.color(palette.text_primary),
);
ui.label(
RichText::new("Нативное 64-битное разрешение путей без ошибок Program Files (x86)")
.size(12.5)
.color(palette.text_secondary),
);
ui.add_space(14.0);
                egui::ScrollArea::vertical()
                    .scroll_bar_visibility(
                        egui::scroll_area::ScrollBarVisibility::VisibleWhenNeeded,
                    )
                    .show(ui, |ui| {

winui_card(ui, &palette, |ui| {
ui.label(
RichText::new("Название стека")
.strong()
.color(palette.text_primary),
);
ui.add_space(4.0);
let resp = ui.add(
egui::TextEdit::singleline(&mut self.config.stacks[idx].name)
.desired_width(ui.available_width()),
);
if resp.changed() {
changed = true;
}
});
ui.add_space(10.0);
winui_card(ui, &palette, |ui| {
ui.label(
RichText::new("Целевая папка с программами или файлами")
.strong()
.color(palette.text_primary),
);
ui.add_space(4.0);
ui.horizontal(|ui| {
let mut path_str = self.config.stacks[idx]
.target_folder
.to_string_lossy()
.to_string();
let edit = ui.add(
egui::TextEdit::singleline(&mut path_str)
.desired_width(ui.available_width() - 105.0),
);
if edit.changed() {
self.config.stacks[idx].target_folder = path_str.into();
changed = true;
}
if ui.button("Обзор...").clicked() {
if let Some(folder) = rfd::FileDialog::new().pick_folder() {
self.config.stacks[idx].target_folder = folder;
changed = true;
}
}
});
});
ui.add_space(10.0);
winui_card(ui, &palette, |ui| {
ui.label(
RichText::new("Режим раскрытия")
.strong()
.color(palette.text_primary),
);
ui.add_space(6.0);
ui.horizontal(|ui| {
changed |= ui
.selectable_value(
&mut self.config.stacks[idx].mode,
DisplayMode::Auto,
"Авто",
)
.changed();
changed |= ui
.selectable_value(
&mut self.config.stacks[idx].mode,
DisplayMode::Fan,
"Веер (Fan)",
)
.changed();
changed |= ui
.selectable_value(
&mut self.config.stacks[idx].mode,
DisplayMode::Grid,
"Сетка (Grid)",
)
.changed();
});
ui.add_space(8.0);
ui.horizontal(|ui| {
ui.label(
RichText::new("Колонок в сетке:")
.color(palette.text_secondary),
);
changed |= ui
.add(
egui::DragValue::new(&mut self.config.stacks[idx].grid_columns)
.range(2..=12),
)
.changed();
if self.config.stacks[idx].mode == DisplayMode::Auto {
ui.add_space(16.0);
ui.label(
RichText::new("Порог перехода в сетку:")
.color(palette.text_secondary),
);
changed |= ui
.add(
egui::DragValue::new(
&mut self.config.stacks[idx].auto_grid_threshold,
)
.range(3..=30),
)
.changed();
}
});
});
ui.add_space(10.0);
winui_card(ui, &palette, |ui| {
ui.label(
RichText::new("Иконка ярлыка стека")
.strong()
.color(palette.text_primary),
);
ui.add_space(6.0);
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
&exe_path,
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
ui.add_space(8.0);
ui.vertical(|ui| {
let icon_desc = self.config.stacks[idx]
.icon_path
.as_ref()
.map(|p| p.to_string_lossy().to_string())
.unwrap_or_else(|| "Стандартная иконка приложения".into());
ui.label(
RichText::new(icon_desc)
.size(12.0)
.color(palette.text_secondary),
);
ui.add_space(6.0);
ui.horizontal(|ui| {
if ui.button("Выбрать иконку...").clicked() {
let mut dialog = rfd::FileDialog::new()
.add_filter("Иконки и программы", &["ico", "exe", "dll"]);
if let Some(icons_dir) = ensure_user_icons_dir() {
dialog = dialog.set_directory(icons_dir);
}
if let Some(file) = dialog.pick_file() {
self.config.stacks[idx].icon_path = Some(file);
self.config.stacks[idx].icon_index = 0;
changed = true;
}
}
if self.config.stacks[idx].icon_path.is_some()
&& ui.button("Сбросить").clicked()
{
self.config.stacks[idx].icon_path = None;
self.config.stacks[idx].icon_index = 0;
changed = true;
}
});
});
});
});
ui.add_space(16.0);
ui.horizontal(|ui| {
let stack_id = self.config.stacks[idx].id.clone();
if ui.button("▶  Тест раскрытия").clicked() {
self.launch_test_stack(&stack_id);
}
ui.add_space(8.0);
let shortcut_btn_label = if self.config.dock_mode {
"🔄  Обновить стек в Доке"
} else {
"📌  Создать / обновить ярлык на столе"
};
if ui.button(shortcut_btn_label).clicked() {
let profile = self.config.stacks[idx].clone();
match self.sync_stack_shortcut(&profile) {
Ok(_) => {
self.status_message =
Some(("Ярлык успешно обновлён".into(), false));
}
Err(e) => {
self.status_message =
Some((format!("Ошибка ярлыка: {}", e), true));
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
});
}
}
fn winui_card(ui: &mut egui::Ui, palette: &WinUiPalette, add_contents: impl FnOnce(&mut egui::Ui)) {
Frame::new()
.fill(palette.card_bg)
.stroke(Stroke::new(1.0, palette.card_border))
.corner_radius(CornerRadius::same(8))
.inner_margin(Margin::same(14))
.show(ui, |ui| {
ui.set_width((ui.available_width() - 8.0).max(100.0));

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
/// Принудительно устанавливает иконку из вшитого app.ico для панели задач Windows (ICON_BIG и ICON_SMALL)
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
let offset_big = LookupIconIdFromDirectoryEx(
ico_bytes.as_ptr(),
true,
48,
48,
LR_DEFAULTCOLOR,
);
if offset_big > 0 && (offset_big as usize) < ico_bytes.len() {
let slice = &ico_bytes[offset_big as usize..];
if let Ok(hicon_big) = CreateIconFromResourceEx(
slice,
true,
0x00030000,
48,
48,
LR_DEFAULTCOLOR,
) {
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
let offset_small = LookupIconIdFromDirectoryEx(
ico_bytes.as_ptr(),
true,
16,
16,
LR_DEFAULTCOLOR,
);
if offset_small > 0 && (offset_small as usize) < ico_bytes.len() {
let slice = &ico_bytes[offset_small as usize..];
if let Ok(hicon_small) = CreateIconFromResourceEx(
slice,
true,
0x00030000,
16,
16,
LR_DEFAULTCOLOR,
) {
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