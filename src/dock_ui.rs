use crate::config::{AppConfig, DockPosition};
use crate::desktop_icons::restore_stacks_to_desktop;
use crate::icons::IconCache;
use crate::layout::get_cursor_and_work_area;
use crate::theme_winui::{apply_theme_preference, WinUiPalette};
use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use std::process::Command;

pub struct DockApp {
    config: AppConfig,
    icon_cache: IconCache,
    positioned: bool,
}

impl DockApp {
    pub fn new(cc: &eframe::CreationContext<'_>, config: AppConfig) -> Self {
        apply_theme_preference(&cc.egui_ctx, config.theme);
        Self {
            config,
            icon_cache: IconCache::default(),
            positioned: false,
        }
    }

    fn open_stack(&self, stack_id: &str) {
        if let Ok(exe) = std::env::current_exe() {
            let _ = Command::new(exe).args(["--stack", stack_id]).spawn();
        }
    }

    fn open_settings(&self) {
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
        // Перечитываем конфиг, если пользователь изменил настройки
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
            || fresh.dock_position != self.config.dock_position;
        self.config = fresh;

        let is_horizontal = matches!(
            self.config.dock_position,
            DockPosition::Bottom | DockPosition::Top
        );

        let item_count = self.config.stacks.len().max(1);
        let btn_size = 44.0;
        let gap = 6.0;
        let padding = 8.0;
        let settings_extra = 44.0;

        let length = padding * 2.0
            + item_count as f32 * btn_size
            + (item_count.saturating_sub(1)) as f32 * gap
            + settings_extra;
        let thickness = btn_size + padding * 2.0;

        let win_size = if is_horizontal {
            Vec2::new(length, thickness)
        } else {
            Vec2::new(thickness, length)
        };

        if need_reposition {
            let ppp = ctx.pixels_per_point();
            let (_, work) = get_cursor_and_work_area(ppp);
            let margin = 10.0;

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

        let is_dark = ctx.style().visuals.dark_mode;
        let palette = WinUiPalette::from_dark_mode(is_dark);
        let exe_path = std::env::current_exe().unwrap_or_default();

        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let panel_rect = ui.max_rect().shrink(1.0);

                // Строго стиль WinUI 3: скруглённая панель 10 px с обводкой 1 px
                ui.painter().rect(
                    panel_rect,
                    CornerRadius::same(10),
                    palette.flyout_bg,
                    Stroke::new(1.0, palette.flyout_border),
                    egui::StrokeKind::Inside,
                );

                // Контекстное меню по правому клику на Док
                let bg_resp =
                    ui.interact(panel_rect, ui.id().with("dock_ctx_menu"), Sense::click());
                bg_resp.context_menu(|ui| {
                    if ui.button("⚙  Настроить стеки...").clicked() {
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

                    // Разделитель и кнопка настроек WinUI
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

                    let (gear_rect, gear_resp) =
                        ui.allocate_exact_size(Vec2::splat(34.0), Sense::click());
                    if gear_resp.hovered() {
                        ui.painter().rect(
                            gear_rect,
                            CornerRadius::same(6),
                            palette.item_hover,
                            Stroke::new(1.0, palette.card_border),
                            egui::StrokeKind::Inside,
                        );
                    }
                    ui.painter().text(
                        gear_rect.center(),
                        egui::Align2::CENTER_CENTER,
                        "⚙",
                        egui::FontId::proportional(17.0),
                        palette.text_secondary,
                    );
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
