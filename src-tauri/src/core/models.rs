//! Core domain models shared across scanning, planning, execution, and IPC.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use crate::core::error::ValidationError;

/// Exact 6 file categories used for grouping and filtering.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum FileCategory {
    Images,
    Videos,
    Audio,
    Documents,
    Archives,
    Others,
}

impl FileCategory {
    /// All 6 categories in canonical display order.
    pub const ALL: [FileCategory; 6] = [
        FileCategory::Images,
        FileCategory::Videos,
        FileCategory::Audio,
        FileCategory::Documents,
        FileCategory::Archives,
        FileCategory::Others,
    ];
}

/// A single regular file discovered during directory scanning.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScannedFile {
    pub original_path: PathBuf,
    pub parent_dir: PathBuf,
    pub original_name: String,
    pub stem: String,
    /// Extension without a leading dot, preserving original casing (empty if none).
    pub extension: String,
    pub category: FileCategory,
    pub size_bytes: u64,
}

/// Options controlling directory traversal in `scanner::scan_directory`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanOptions {
    pub root_dir: PathBuf,
    pub include_subfolders: bool,
    pub include_hidden: bool,
}

impl ScanOptions {
    pub fn new(root_dir: impl Into<PathBuf>) -> Self {
        Self {
            root_dir: root_dir.into(),
            include_subfolders: false,
            include_hidden: false,
        }
    }
}

/// Aggregated result of scanning a target directory.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScanResult {
    pub root_dir: PathBuf,
    pub files: Vec<ScannedFile>,
    pub category_counts: BTreeMap<FileCategory, usize>,
    /// Counts keyed by lowercase extension without a leading dot (`""` for extensionless files).
    pub extension_counts: BTreeMap<String, usize>,
    /// All immediate entry names (files, subdirectories, hidden, system, symlinks) per visited
    /// directory, used by the planner for complete collision safety.
    pub siblings_by_dir: BTreeMap<PathBuf, Vec<String>>,
    pub skipped_system_count: usize,
    pub skipped_hidden_count: usize,
    pub skipped_symlink_count: usize,
}

/// Generic filter selection supporting All, None, or an explicit subset.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "values", rename_all = "camelCase")]
pub enum FilterSelection<T: Ord> {
    All,
    None,
    Only(BTreeSet<T>),
}

/// Shared filter criteria across all renaming modes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FileFilter {
    pub categories: FilterSelection<FileCategory>,
    /// Extension names without leading dots (matched case-insensitively).
    pub extensions: FilterSelection<String>,
}

impl Default for FileFilter {
    fn default() -> Self {
        Self {
            categories: FilterSelection::All,
            extensions: FilterSelection::All,
        }
    }
}

/// Scope for Mode 1 `NumericOnly` numbering and padding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum NumericScope {
    #[default]
    PerFolder,
    Global,
}

/// Behavior when a planned target name collides case-insensitively within its parent folder.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CollisionHandling {
    #[default]
    Skip,
    AutoSuffix,
}

/// Letter casing for Mode 1 `Alphanumeric` and `Alphabetical` random suffixes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum RandomSuffixCase {
    #[default]
    Lowercase,
    Uppercase,
    Mixed,
}

/// Planner settings subset (persisted in Milestone 3 under `settings.json`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannerSettings {
    pub numeric_scope: NumericScope,
    pub collision_handling: CollisionHandling,
    pub random_suffix_case: RandomSuffixCase,
}

/// Strategy for Mode 1 (`Randomize & Rename`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RandomizeStrategy {
    NumericOnly,
    /// Length must be in `2..=5`.
    Alphanumeric {
        length: u8,
    },
    /// Length must be in `2..=5`.
    Alphabetical {
        length: u8,
    },
}

/// Exact 5 case conversion styles for Mode 3 (`Case Converter`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum CaseStyle {
    SentenceCase,
    LowerCase,
    UpperCase,
    CapitalizedCase,
    TitleCase,
}

/// Configuration for the active rename mode.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(
    tag = "mode",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum RenameMode {
    Randomize {
        prefix: String,
        strategy: RandomizeStrategy,
        seed: Option<u64>,
    },
    CleanDots {
        normalize_spaces: bool,
    },
    CaseConvert {
        style: CaseStyle,
    },
}

/// Reason a planned item was skipped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SkipReason {
    NoOp,
    Collision,
}

/// Status of an individual planned rename operation.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "reason", rename_all = "camelCase")]
pub enum PlanStatus {
    Pending,
    Skipped(SkipReason),
    Invalid(ValidationError),
}

/// A single planned rename operation produced by `planner::build_plan`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedItem {
    pub original_path: PathBuf,
    pub parent_dir: PathBuf,
    pub original_name: String,
    pub target_name: String,
    pub target_path: PathBuf,
    pub status: PlanStatus,
    pub collision_resolved: bool,
}

/// Summary of a complete rename plan.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RenamePlan {
    pub items: Vec<PlannedItem>,
    pub pending_count: usize,
    pub skipped_noop_count: usize,
    pub skipped_collision_count: usize,
    pub invalid_count: usize,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rename_mode_serde_uses_camel_case_struct_fields() {
        let clean_json = r#"{"mode":"cleanDots","normalizeSpaces":true}"#;
        let parsed: RenameMode = serde_json::from_str(clean_json).unwrap();
        assert_eq!(
            parsed,
            RenameMode::CleanDots {
                normalize_spaces: true
            }
        );
        assert_eq!(serde_json::to_string(&parsed).unwrap(), clean_json);

        let rand_mode = RenameMode::Randomize {
            prefix: "trip_".to_string(),
            strategy: RandomizeStrategy::Alphanumeric { length: 4 },
            seed: Some(42),
        };
        let rand_json = serde_json::to_string(&rand_mode).unwrap();
        assert_eq!(
            serde_json::from_str::<RenameMode>(&rand_json).unwrap(),
            rand_mode
        );

        let case_mode = RenameMode::CaseConvert {
            style: CaseStyle::TitleCase,
        };
        let case_json = serde_json::to_string(&case_mode).unwrap();
        assert_eq!(case_json, r#"{"mode":"caseConvert","style":"titleCase"}"#);
        assert_eq!(
            serde_json::from_str::<RenameMode>(&case_json).unwrap(),
            case_mode
        );
    }
}
