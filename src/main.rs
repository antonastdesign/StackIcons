#![windows_subsystem = "windows"]
#![allow(float_literal_f32_fallback)]

mod autostart;
mod config;
mod desktop_icons;
mod dock_ui;
mod i18n;
mod icons;
mod layout;
mod scanner;
mod settings_ui;
mod shortcut;
mod stack_ui;
mod theme_winui;
mod updater;

use config::AppConfig;
use dock_ui::DockApp;
use settings_ui::SettingsApp;
use stack_ui::StackFlyoutApp;
use std::sync::Arc;

enum LaunchMode {
    Settings,
    Stack(String),
    Dock,
}

fn parse_launch_mode() -> LaunchMode {
    let args: Vec<String> = std::env::args().collect();
    let mut i = 1;
    while i < args.len() {
        match args[i].as_str() {
            "--stack" => {
                if let Some(id) = args.get(i + 1) {
                    return LaunchMode::Stack(id.clone());
                }
            }
            "--dock" => {
                return LaunchMode::Dock;
            }
            "--autostart-check" => {
                let config = crate::config::AppConfig::load();
                return if config.dock_mode {
                    LaunchMode::Dock
                } else {
                    LaunchMode::Settings
                };
            }
            _ => {}
        }
        i += 1;
    }
    LaunchMode::Settings
}

fn load_embedded_icon() -> Option<Arc<egui::IconData>> {
    let ico_bytes = include_bytes!("../assets/app.ico");
    let img = image::load_from_memory(ico_bytes).ok()?.into_rgba8();
    let (width, height) = img.dimensions();
    Some(Arc::new(egui::IconData {
        rgba: img.into_raw(),
        width,
        height,
    }))
}

fn main() -> eframe::Result<()> {
    let _ = autostart::ensure_user_icons_dir();

    let mode = parse_launch_mode();
    let config = AppConfig::load();

    match mode {
        LaunchMode::Stack(stack_id) => {
            let Some(profile) = config.find_stack(&stack_id).cloned() else {
                return Ok(());
            };

            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_always_on_top()
                    .with_taskbar(false)
                    .with_inner_size(egui::vec2(200.0, 200.0)),
                ..Default::default()
            };

            eframe::run_native(
                "StackFlyout",
                options,
                Box::new(move |cc| Ok(Box::new(StackFlyoutApp::new(cc, config, profile)))),
            )
        }

        LaunchMode::Dock => {
            if !config.dock_mode {
                return Ok(());
            }

            let options = eframe::NativeOptions {
                viewport: egui::ViewportBuilder::default()
                    .with_decorations(false)
                    .with_transparent(true)
                    .with_taskbar(false)
                    .with_inner_size(egui::vec2(300.0, 60.0)),
                ..Default::default()
            };

            eframe::run_native(
                "StackDock",
                options,
                Box::new(move |cc| Ok(Box::new(DockApp::new(cc, config)))),
            )
        }

        LaunchMode::Settings => {
            let mut viewport = egui::ViewportBuilder::default()
                .with_inner_size(egui::vec2(900.0, 660.0))
                .with_min_inner_size(egui::vec2(780.0, 560.0))
                .with_maximized(false)
                .with_resizable(true)
                .with_decorations(false)
                .with_transparent(true);

            if let Some(icon) = load_embedded_icon() {
                viewport = viewport.with_icon(icon);
            }

            let options = eframe::NativeOptions {
                viewport,
                ..Default::default()
            };

            let t = crate::i18n::tr(crate::i18n::resolve_lang(config.language));
            eframe::run_native(
                t.window_title,
                options,
                Box::new(move |cc| Ok(Box::new(SettingsApp::new(cc, config)))),
            )
        }
    }
}
