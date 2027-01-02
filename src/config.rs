use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DisplayMode {
    #[default]
    Auto,
    Fan,
    Grid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeSetting {
    #[default]
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum AppLanguage {
    #[default]
    System,
    Russian,
    Belarusian,
    English,
    French,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum DockPosition {
    #[default]
    Bottom,
    Top,
    Left,
    Right,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum StackOpenTrigger {
    Hover,
    #[default]
    SingleClick,
    DoubleClick,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StackProfile {
    pub id: String,
    pub name: String,
    pub target_folder: PathBuf,
    #[serde(default)]
    pub mode: DisplayMode,
    #[serde(default = "default_grid_columns")]
    pub grid_columns: usize,
    #[serde(default = "default_auto_threshold")]
    pub auto_grid_threshold: usize,
    #[serde(default)]
    pub icon_path: Option<PathBuf>,
    #[serde(default)]
    pub icon_index: i32,
}

fn default_grid_columns() -> usize {
    5
}

fn default_auto_threshold() -> usize {
    10
}

impl StackProfile {
    pub fn new(id: String, name: String, target_folder: PathBuf) -> Self {
        Self {
            id,
            name,
            target_folder,
            mode: DisplayMode::Auto,
            grid_columns: 5,
            auto_grid_threshold: 10,
            icon_path: None,
            icon_index: 0,
        }
    }
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub theme: ThemeSetting,
    #[serde(default)]
    pub stack_open_trigger: StackOpenTrigger,
    #[serde(default)]
    pub dock_mode: bool,
    #[serde(default)]
    pub dock_recycle_bin: bool,
    #[serde(default)]
    pub dock_show_labels: bool,
    #[serde(default)]
    pub dock_position: DockPosition,
    #[serde(default = "default_dock_margin")]
    pub dock_margin: f32,
    #[serde(default = "default_true")]
    pub show_stack_title_in_grid: bool,
    #[serde(default)]
    pub watch_desktop: bool,
    #[serde(default)]
    pub stacks: Vec<StackProfile>,
    #[serde(default)]
    pub desktop_positions: HashMap<String, (i32, i32)>,
    #[serde(default)]
    pub language: AppLanguage,
    #[serde(default)]
    pub last_update_check_ts: Option<u64>,
}

fn default_dock_margin() -> f32 {
    58.0
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeSetting::System,
            dock_mode: false,
            stack_open_trigger: StackOpenTrigger::SingleClick,
            dock_position: DockPosition::Bottom,
            stacks: Vec::new(),
            desktop_positions: HashMap::new(),
            dock_margin: 58.0,
            dock_recycle_bin: false,
            dock_show_labels: false,
            language: AppLanguage::System,
            show_stack_title_in_grid: true,
            last_update_check_ts: None,
             watch_desktop: false,
        }
    }
}

impl AppConfig {
    pub fn exe_dir() -> PathBuf {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|parent| parent.to_path_buf()))
            .unwrap_or_else(|| PathBuf::from("."))
    }

    fn legacy_data_dir() -> Option<PathBuf> {
        std::env::var("APPDATA")
            .ok()
            .map(|appdata| PathBuf::from(appdata).join("Stack Icons"))
    }

    pub fn data_dir() -> PathBuf {
        // Если рядом с .exe лежит файл portable.txt — храним настройки рядом с программой
        let exe_dir = Self::exe_dir();
        if exe_dir.join("portable.txt").exists() {
            return exe_dir;
        }

        // Основная папка данных пользователя: «Документы\Stack Icons»
        if let Some(docs) = user_documents_dir() {
            let dir = docs.join("Stack Icons");
            let _ = fs::create_dir_all(&dir);
            return dir;
        }

        // Запасной вариант (%APPDATA%\Stack Icons)
        if let Some(legacy) = Self::legacy_data_dir() {
            let _ = fs::create_dir_all(&legacy);
            return legacy;
        }

        exe_dir
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("stacks.json")
    }

    pub fn dock_storage_dir() -> PathBuf {
        Self::data_dir().join("dock_storage")
    }

    pub fn desktop_backup_dir() -> PathBuf {
        let dir = Self::data_dir().join("Desktop Backup");
        let _ = fs::create_dir_all(&dir);
        dir
    }

    pub fn load() -> Self {
        let path = Self::config_path();
        let _ = Self::desktop_backup_dir();

        // Автоматический перенос stacks.json и dock_storage из старой папки %APPDATA%\Stack Icons
        if !path.exists() {
            if let Some(old_dir) = Self::legacy_data_dir() {
                let old_cfg = old_dir.join("stacks.json");
                if old_cfg.exists() {
                    let _ = fs::copy(&old_cfg, &path);
                }

                let old_dock = old_dir.join("dock_storage");
                let new_dock = Self::dock_storage_dir();
                if old_dock.exists() && !new_dock.exists() {
                    let _ = fs::create_dir_all(&new_dock);
                    if let Ok(entries) = fs::read_dir(&old_dock) {
                        for entry in entries.flatten() {
                            let target = new_dock.join(entry.file_name());
                            let _ = fs::copy(entry.path(), target);
                        }
                    }
                }
            }
        }

        if !path.exists() {
            let default_cfg = Self::default();
            let _ = default_cfg.save();
            return default_cfg;
        }

        match fs::read_to_string(&path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path();
        if let Some(parent) = path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        let json =
            serde_json::to_string_pretty(self).context("Не удалось сериализовать конфигурацию")?;
        fs::write(&path, json)
            .with_context(|| format!("Не удалось записать файл настроек: {:?}", path))?;
        Ok(())
    }

    pub fn find_stack(&self, id: &str) -> Option<&StackProfile> {
        self.stacks.iter().find(|s| s.id == id)
    }

    pub fn needs_desktop_watcher(&self) -> bool {
        self.watch_desktop
            || (!self.dock_mode
                && matches!(
                    self.stack_open_trigger,
                    StackOpenTrigger::Hover | StackOpenTrigger::SingleClick
                ))
    }
}
fn user_documents_dir() -> Option<PathBuf> {
    use windows::Win32::System::Com::CoTaskMemFree;
    use windows::Win32::UI::Shell::{FOLDERID_Documents, SHGetKnownFolderPath, KNOWN_FOLDER_FLAG};

    unsafe {
        let raw = SHGetKnownFolderPath(&FOLDERID_Documents, KNOWN_FOLDER_FLAG(0), None).ok()?;
        let path_str = raw.to_string().ok();
        CoTaskMemFree(Some(raw.0 as *const _));
        path_str.map(PathBuf::from)
    }
}
