//! Core backend modules for Renamify.
//!
//! 100% of file system, scanning, planning, collision handling, two-phase
//! renaming, undo, crash recovery, and settings logic belongs here.
//! Modules are scaffolded as placeholders in Milestone 1 and implemented in
//! Milestones 2–3.

pub mod error;
pub mod executor;
pub mod models;
pub mod path_utils;
pub mod planner;
pub mod recovery;
pub mod scanner;
pub mod settings;
pub mod undo;

/// Application semantic version matching `Cargo.toml` and `tauri.conf.json`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

#[cfg(test)]
mod tests {
    use super::APP_VERSION;

    #[test]
    fn app_version_matches_milestone_1() {
        assert_eq!(APP_VERSION, "0.1.0");
    }
}
