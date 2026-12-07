use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DisplayMode {
    Auto,
    Fan,
    Grid,
}

impl Default for DisplayMode {
    fn default() -> Self {
        Self::Auto
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemeSetting {
    System,
    Light,
    Dark,
}

impl Default for ThemeSetting {
    fn default() -> Self {
        Self::System
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DockPosition {
    Bottom,
    Top,
    Left,
    Right,
}

impl Default for DockPosition {
    fn default() -> Self {
        Self::Bottom
    }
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    #[serde(default)]
    pub theme: ThemeSetting,
    #[serde(default)]
    pub dock_mode: bool,
    #[serde(default)]
    pub dock_position: DockPosition,
    #[serde(default = "default_dock_margin")]
    pub dock_margin: f32,
    #[serde(default)]
    pub stacks: Vec<StackProfile>,
    #[serde(default)]
    pub desktop_positions: HashMap<String, (i32, i32)>,
}

fn default_dock_margin() -> f32 {
    58.0
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            theme: ThemeSetting::System,
            dock_mode: false,
            dock_position: DockPosition::Bottom,
            stacks: Vec::new(),
            desktop_positions: HashMap::new(),
            dock_margin: 58.0,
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

    pub fn data_dir() -> PathBuf {
        // Если рядом с .exe лежит файл portable.txt — храним настройки рядом с программой
        let exe_dir = Self::exe_dir();
        if exe_dir.join("portable.txt").exists() {
            return exe_dir;
        }

        // Иначе используем стандартную папку данных пользователя (%APPDATA%\Stack Icons)
        if let Ok(appdata) = std::env::var("APPDATA") {
            let dir = PathBuf::from(appdata).join("Stack Icons");
            let _ = fs::create_dir_all(&dir);
            return dir;
        }

        exe_dir
    }

    pub fn config_path() -> PathBuf {
        Self::data_dir().join("stacks.json")
    }

    pub fn dock_storage_dir() -> PathBuf {
        Self::data_dir().join("dock_storage")
    }


    pub fn load() -> Self {
        let path = Self::config_path();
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
        let json = serde_json::to_string_pretty(self)
            .context("Не удалось сериализовать конфигурацию")?;
        fs::write(&path, json)
            .with_context(|| format!("Не удалось записать файл настроек: {:?}", path))?;
        Ok(())
    }

    pub fn find_stack(&self, id: &str) -> Option<&StackProfile> {
        self.stacks.iter().find(|s| s.id == id)
    }
}
