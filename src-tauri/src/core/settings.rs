//! Application settings persistence under `%APPDATA%\Renamify\settings.json`.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::core::error::CoreError;
use crate::core::models::{CollisionHandling, NumericScope, PlannerSettings, RandomSuffixCase};
use crate::core::path_utils::{atomic_write_json, to_extended_length_path};

/// Filename used inside the Renamify application data directory.
pub const SETTINGS_FILE_NAME: &str = "settings.json";

/// Application UI theme preference.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ThemePreference {
    #[default]
    System,
    Light,
    Dark,
}

/// Curated macOS-inspired accent color presets (macOS Blue default + 5 variants).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum AccentColor {
    #[default]
    Blue,
    Purple,
    Pink,
    Orange,
    Green,
    Graphite,
}

/// Exact 6 locked application settings persisted to `%APPDATA%\Renamify\settings.json`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemePreference,
    pub accent_color: AccentColor,
    pub numeric_scope: NumericScope,
    pub collision_handling: CollisionHandling,
    pub random_suffix_case: RandomSuffixCase,
    pub include_hidden_files: bool,
}

impl AppSettings {
    /// Extracts the subset of settings required by `planner::build_plan`.
    pub fn to_planner_settings(&self) -> PlannerSettings {
        PlannerSettings {
            numeric_scope: self.numeric_scope,
            collision_handling: self.collision_handling,
            random_suffix_case: self.random_suffix_case,
        }
    }
}

/// Resolves the default Renamify persistent data directory (`%APPDATA%\Renamify\`).
pub fn default_data_dir() -> Result<PathBuf, CoreError> {
    if let Some(appdata) = std::env::var_os("APPDATA") {
        if !appdata.is_empty() {
            return Ok(PathBuf::from(appdata).join("Renamify"));
        }
    }

    if let Some(profile) = std::env::var_os("USERPROFILE") {
        if !profile.is_empty() {
            return Ok(PathBuf::from(profile)
                .join("AppData")
                .join("Roaming")
                .join("Renamify"));
        }
    }

    #[cfg(not(windows))]
    if let Some(home) = std::env::var_os("HOME") {
        if !home.is_empty() {
            return Ok(PathBuf::from(home).join(".config").join("Renamify"));
        }
    }

    Err(CoreError::DataDirUnavailable(
        "APPDATA environment variable is not set".to_string(),
    ))
}

/// Returns the full path to `settings.json` inside `data_dir`.
pub fn settings_file_path(data_dir: &Path) -> PathBuf {
    data_dir.join(SETTINGS_FILE_NAME)
}

/// Loads `settings.json` from `data_dir`, gracefully falling back to [`AppSettings::default`]
/// if the file is missing, unreadable, or contains corrupted JSON. Never panics.
pub fn load_settings(data_dir: &Path) -> AppSettings {
    let path = settings_file_path(data_dir);
    let ext_path = to_extended_length_path(&path);

    let bytes = match fs::read(&ext_path) {
        Ok(b) => b,
        Err(_) => return AppSettings::default(),
    };

    serde_json::from_slice::<AppSettings>(&bytes).unwrap_or_default()
}

/// Atomically persists `settings` to `data_dir/settings.json`, creating `data_dir` if missing.
pub fn save_settings(data_dir: &Path, settings: &AppSettings) -> Result<(), CoreError> {
    atomic_write_json(data_dir, SETTINGS_FILE_NAME, settings)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    #[test]
    fn defaults_match_locked_specification() {
        let defaults = AppSettings::default();
        assert_eq!(defaults.theme, ThemePreference::System);
        assert_eq!(defaults.accent_color, AccentColor::Blue);
        assert_eq!(defaults.numeric_scope, NumericScope::PerFolder);
        assert_eq!(defaults.collision_handling, CollisionHandling::Skip);
        assert_eq!(defaults.random_suffix_case, RandomSuffixCase::Lowercase);
        assert!(!defaults.include_hidden_files);
        assert_eq!(defaults.to_planner_settings(), PlannerSettings::default());
    }

    #[test]
    fn missing_and_corrupt_settings_fall_back_safely() {
        let tmp = TempDir::new().unwrap();
        assert_eq!(load_settings(tmp.path()), AppSettings::default());

        fs::write(settings_file_path(tmp.path()), b"{ not valid json").unwrap();
        assert_eq!(load_settings(tmp.path()), AppSettings::default());
    }
}
