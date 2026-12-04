use std::fs;
use std::path::PathBuf;

use directories::{ProjectDirs, UserDirs};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum Language {
    #[default]
    Vi,
    En,
}

impl Language {
    pub fn toggle(self) -> Self {
        match self {
            Self::Vi => Self::En,
            Self::En => Self::Vi,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::Vi => "VI",
            Self::En => "EN",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum ThemeMode {
    #[default]
    Dark,
    Light,
}

impl ThemeMode {
    pub fn toggle(self) -> Self {
        match self {
            Self::Dark => Self::Light,
            Self::Light => Self::Dark,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppSettings {
    pub download_dir: PathBuf,
    pub download_limit_kib: u32,
    pub upload_limit_kib: u32,
    pub listen_port: u16,
    pub enable_dht: bool,
    pub enable_upnp: bool,
    pub language: Language,
    pub theme: ThemeMode,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            download_dir: default_download_dir(),
            download_limit_kib: 0,
            upload_limit_kib: 0,
            listen_port: 0,
            enable_dht: true,
            enable_upnp: true,
            language: Language::Vi,
            theme: ThemeMode::Dark,
        }
    }
}

fn default_download_dir() -> PathBuf {
    UserDirs::new()
        .and_then(|u| u.download_dir().map(PathBuf::from))
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join("downloads")
        })
}

pub fn app_data_dir() -> PathBuf {
    let dir = ProjectDirs::from("com", "rusttorrent", "RustTorrent")
        .map(|p| p.data_local_dir().to_path_buf())
        .unwrap_or_else(|| {
            std::env::current_dir()
                .unwrap_or_else(|_| PathBuf::from("."))
                .join(".rusttorrent")
        });
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn session_data_dir() -> PathBuf {
    let dir = app_data_dir().join("session");
    let _ = fs::create_dir_all(&dir);
    dir
}

fn settings_file_path() -> PathBuf {
    app_data_dir().join("settings.json")
}

impl AppSettings {
    pub fn load() -> Self {
        let path = settings_file_path();
        match fs::read_to_string(&path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    pub fn save(&self) -> anyhow::Result<()> {
        let path = settings_file_path();
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let json = serde_json::to_string_pretty(self)?;
        fs::write(path, json)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_defaults_are_sane() {
        let s = AppSettings::default();
        assert_eq!(s.download_limit_kib, 0);
        assert_eq!(s.upload_limit_kib, 0);
        assert_eq!(s.listen_port, 0);
        assert!(s.enable_dht);
        assert!(s.enable_upnp);
        assert_eq!(s.language, Language::Vi);
        assert_eq!(s.theme, ThemeMode::Dark);
        assert!(!s.download_dir.as_os_str().is_empty());
    }

    #[test]
    fn settings_json_roundtrip() {
        let original = AppSettings {
            download_dir: PathBuf::from("D:\\Torrents"),
            download_limit_kib: 4096,
            upload_limit_kib: 512,
            listen_port: 51413,
            enable_dht: false,
            enable_upnp: false,
            language: Language::En,
            theme: ThemeMode::Light,
        };

        let json = serde_json::to_string(&original).expect("serialize settings");
        let parsed: AppSettings = serde_json::from_str(&json).expect("deserialize settings");
        assert_eq!(original, parsed);
    }

    #[test]
    fn toggles_switch_variants() {
        assert_eq!(Language::Vi.toggle(), Language::En);
        assert_eq!(Language::En.toggle(), Language::Vi);
        assert_eq!(ThemeMode::Dark.toggle(), ThemeMode::Light);
        assert_eq!(ThemeMode::Light.toggle(), ThemeMode::Dark);
    }
}
