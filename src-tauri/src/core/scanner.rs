//! File system scanning, 6-category classification, and shared filtering.

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

use walkdir::WalkDir;

use crate::core::error::CoreError;
use crate::core::models::{
    FileCategory, FileFilter, FilterSelection, ScanOptions, ScanResult, ScannedFile,
};
use crate::core::path_utils::{case_insensitive_key, split_stem_and_extension};

#[cfg(windows)]
const FILE_ATTRIBUTE_HIDDEN: u32 = 0x0000_0002;
#[cfg(windows)]
const FILE_ATTRIBUTE_SYSTEM: u32 = 0x0000_0004;

/// Classifies a file extension (without leading dot, case-insensitive) into one of the exact
/// 6 Renamify file categories.
pub fn classify_extension(extension: &str) -> FileCategory {
    match extension.to_ascii_lowercase().as_str() {
        "jpg" | "jpeg" | "png" | "gif" | "webp" | "bmp" | "svg" | "ico" | "tif" | "tiff"
        | "heic" | "heif" | "avif" | "raw" | "cr2" | "nef" | "arw" | "dng" | "psd" => {
            FileCategory::Images
        }
        "mp4" | "mkv" | "avi" | "mov" | "wmv" | "flv" | "webm" | "m4v" | "mpg" | "mpeg" | "3gp"
        | "ts" | "mts" | "m2ts" => FileCategory::Videos,
        "mp3" | "wav" | "flac" | "aac" | "ogg" | "m4a" | "wma" | "opus" | "aiff" | "alac"
        | "mid" | "midi" => FileCategory::Audio,
        "pdf" | "doc" | "docx" | "xls" | "xlsx" | "ppt" | "pptx" | "txt" | "md" | "rtf" | "odt"
        | "ods" | "odp" | "csv" | "json" | "xml" | "yaml" | "yml" | "toml" | "ini" | "log"
        | "epub" | "html" | "htm" => FileCategory::Documents,
        "zip" | "rar" | "7z" | "tar" | "gz" | "bz2" | "xz" | "zst" | "tgz" | "tbz2" | "txz"
        | "tar.gz" | "tar.bz2" | "tar.xz" | "tar.zst" | "tar.lz" | "tar.lzma" | "tar.sz"
        | "tar.br" | "tar.z" | "iso" | "cab" | "dmg" => FileCategory::Archives,
        _ => FileCategory::Others,
    }
}

/// Scans `options.root_dir` deterministically without following symlinks.
///
/// - Never filters out `root_dir` (`depth == 0`) even if `root_dir` itself has
///   `FILE_ATTRIBUTE_HIDDEN` or `FILE_ATTRIBUTE_SYSTEM`.
/// - On Windows, `include_hidden = false` checks `FILE_ATTRIBUTE_HIDDEN` only (matching Windows
///   Explorer; dotfiles without `FILE_ATTRIBUTE_HIDDEN` are not treated as hidden).
/// - Always skips `FILE_ATTRIBUTE_SYSTEM` entries and never descends into system or hidden
///   subdirectories (when `include_hidden = false`) at `depth > 0`.
/// - Populates `siblings_by_dir` with ALL immediate entry names (files, subdirectories, hidden,
///   system, and symlinks) in every visited directory via `fs::read_dir` for complete collision
///   safety.
pub fn scan_directory(options: &ScanOptions) -> Result<ScanResult, CoreError> {
    let root = &options.root_dir;
    let root_meta = fs::symlink_metadata(root).map_err(|err| {
        if err.kind() == std::io::ErrorKind::NotFound {
            CoreError::PathNotFound(root.display().to_string())
        } else {
            CoreError::Io {
                path: root.display().to_string(),
                source: err,
            }
        }
    })?;

    if !root_meta.is_dir() {
        return Err(CoreError::NotADirectory(root.display().to_string()));
    }

    let mut files: Vec<ScannedFile> = Vec::new();
    let mut category_counts: BTreeMap<FileCategory, usize> = BTreeMap::new();
    let mut extension_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut siblings_by_dir: BTreeMap<PathBuf, Vec<String>> = BTreeMap::new();
    let mut skipped_system_count = 0usize;
    let mut skipped_hidden_count = 0usize;
    let mut skipped_symlink_count = 0usize;

    let mut walker = WalkDir::new(root).follow_links(false);
    if !options.include_subfolders {
        walker = walker.max_depth(1);
    }

    let mut iter = walker.into_iter();
    while let Some(next_entry) = iter.next() {
        let entry = match next_entry {
            Ok(e) => e,
            Err(err) => {
                // Propagate I/O errors cleanly.
                let err_path = err
                    .path()
                    .map(|p| p.display().to_string())
                    .unwrap_or_else(|| root.display().to_string());
                let io_err = err
                    .into_io_error()
                    .unwrap_or_else(|| std::io::Error::other("walkdir traversal error"));
                return Err(CoreError::Io {
                    path: err_path,
                    source: io_err,
                });
            }
        };

        let depth = entry.depth();
        let path = entry.path();

        // Depth 0 is the explicitly selected root_dir: never filter it out.
        if depth == 0 {
            record_all_immediate_siblings(path, &mut siblings_by_dir)?;
            continue;
        }

        // Never follow symlinks and skip symlink entries themselves.
        if entry.path_is_symlink() || entry.file_type().is_symlink() {
            skipped_symlink_count += 1;
            if entry.file_type().is_dir() {
                iter.skip_current_dir();
            }
            continue;
        }

        let metadata = match entry.metadata() {
            Ok(m) => m,
            Err(err) => {
                let io_err = err
                    .into_io_error()
                    .unwrap_or_else(|| std::io::Error::other("metadata read error"));
                return Err(CoreError::Io {
                    path: path.display().to_string(),
                    source: io_err,
                });
            }
        };

        // Always skip system entries on Windows.
        if is_system_entry(&metadata) {
            skipped_system_count += 1;
            if metadata.is_dir() {
                iter.skip_current_dir();
            }
            continue;
        }

        // Skip hidden entries (and avoid descending into hidden subdirectories) unless enabled.
        if !options.include_hidden && is_hidden_entry(&metadata) {
            skipped_hidden_count += 1;
            if metadata.is_dir() {
                iter.skip_current_dir();
            }
            continue;
        }

        if metadata.is_dir() {
            record_all_immediate_siblings(path, &mut siblings_by_dir)?;
            continue;
        }

        if !metadata.is_file() {
            continue;
        }

        let original_name = match path.file_name().and_then(|n| n.to_str()) {
            Some(name) => name.to_string(),
            None => continue,
        };
        let parent_dir = path
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_else(|| root.to_path_buf());

        let (stem_str, ext_str) = split_stem_and_extension(&original_name);
        let category = classify_extension(ext_str);
        let lower_ext = ext_str.to_ascii_lowercase();

        *category_counts.entry(category).or_insert(0) += 1;
        *extension_counts.entry(lower_ext).or_insert(0) += 1;

        files.push(ScannedFile {
            original_path: path.to_path_buf(),
            parent_dir,
            original_name: original_name.clone(),
            stem: stem_str.to_string(),
            extension: ext_str.to_string(),
            category,
            size_bytes: metadata.len(),
        });
    }

    // Deterministic ordering across runs and filesystems.
    files.sort_by(|a, b| {
        let a_dir = case_insensitive_key(&a.parent_dir.to_string_lossy());
        let b_dir = case_insensitive_key(&b.parent_dir.to_string_lossy());
        a_dir
            .cmp(&b_dir)
            .then_with(|| a.parent_dir.cmp(&b.parent_dir))
            .then_with(|| {
                case_insensitive_key(&a.original_name).cmp(&case_insensitive_key(&b.original_name))
            })
            .then_with(|| a.original_name.cmp(&b.original_name))
    });

    Ok(ScanResult {
        root_dir: root.to_path_buf(),
        files,
        category_counts,
        extension_counts,
        siblings_by_dir,
        skipped_system_count,
        skipped_hidden_count,
        skipped_symlink_count,
    })
}

/// Reads ALL immediate entry names in `dir` (including hidden files, system files, symlinks,
/// and subdirectories) so collision detection never overlooks a skipped sibling.
fn record_all_immediate_siblings(
    dir: &Path,
    siblings_by_dir: &mut BTreeMap<PathBuf, Vec<String>>,
) -> Result<(), CoreError> {
    let entries = fs::read_dir(dir).map_err(|source| CoreError::Io {
        path: dir.display().to_string(),
        source,
    })?;

    let mut names: Vec<String> = Vec::new();
    for entry_res in entries {
        let entry = entry_res.map_err(|source| CoreError::Io {
            path: dir.display().to_string(),
            source,
        })?;
        if let Some(name) = entry.file_name().to_str() {
            names.push(name.to_string());
        }
    }

    names.sort_by(|a, b| {
        case_insensitive_key(a)
            .cmp(&case_insensitive_key(b))
            .then_with(|| a.cmp(b))
    });

    siblings_by_dir.insert(dir.to_path_buf(), names);
    Ok(())
}

/// Applies shared category and extension filters while preserving deterministic ordering.
pub fn apply_filter(files: &[ScannedFile], filter: &FileFilter) -> Vec<ScannedFile> {
    let normalized_exts: Option<BTreeSet<String>> = match &filter.extensions {
        FilterSelection::Only(set) => Some(
            set.iter()
                .map(|e| e.trim_start_matches('.').to_ascii_lowercase())
                .collect(),
        ),
        _ => None,
    };

    files
        .iter()
        .filter(|file| {
            let cat_ok = match &filter.categories {
                FilterSelection::All => true,
                FilterSelection::None => false,
                FilterSelection::Only(set) => set.contains(&file.category),
            };
            if !cat_ok {
                return false;
            }

            match &filter.extensions {
                FilterSelection::All => true,
                FilterSelection::None => false,
                FilterSelection::Only(_) => {
                    let lower_ext = file.extension.to_ascii_lowercase();
                    normalized_exts
                        .as_ref()
                        .is_some_and(|set| set.contains(&lower_ext))
                }
            }
        })
        .cloned()
        .collect()
}

#[cfg(windows)]
fn is_hidden_entry(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    (metadata.file_attributes() & FILE_ATTRIBUTE_HIDDEN) != 0
}

#[cfg(not(windows))]
fn is_hidden_entry(_metadata: &fs::Metadata) -> bool {
    false
}

#[cfg(windows)]
fn is_system_entry(metadata: &fs::Metadata) -> bool {
    use std::os::windows::fs::MetadataExt;
    (metadata.file_attributes() & FILE_ATTRIBUTE_SYSTEM) != 0
}

#[cfg(not(windows))]
fn is_system_entry(_metadata: &fs::Metadata) -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::File;
    use tempfile::TempDir;

    #[cfg(windows)]
    fn set_windows_attrib(path: &Path, flag: &str) {
        let status = std::process::Command::new("attrib")
            .arg(flag)
            .arg(path)
            .status()
            .expect("failed to execute attrib");
        assert!(status.success(), "attrib {flag} failed on {:?}", path);
    }

    #[test]
    fn classifies_all_six_categories() {
        assert_eq!(classify_extension("JPG"), FileCategory::Images);
        assert_eq!(classify_extension("mp4"), FileCategory::Videos);
        assert_eq!(classify_extension("flac"), FileCategory::Audio);
        assert_eq!(classify_extension("pdf"), FileCategory::Documents);
        assert_eq!(classify_extension("tar.gz"), FileCategory::Archives);
        assert_eq!(classify_extension("unknownext"), FileCategory::Others);
        assert_eq!(classify_extension(""), FileCategory::Others);
    }

    #[test]
    fn scans_flat_and_recursive_and_applies_filters() {
        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        File::create(root.join("b.jpg")).unwrap();
        File::create(root.join("a.pdf")).unwrap();
        File::create(root.join(".gitignore")).unwrap();
        let sub = root.join("nested");
        fs::create_dir(&sub).unwrap();
        File::create(sub.join("clip.mp4")).unwrap();
        File::create(sub.join("archive.tar.gz")).unwrap();

        // Flat scan: should include dotfiles (no FILE_ATTRIBUTE_HIDDEN on Windows) and skip nested.
        let flat = scan_directory(&ScanOptions::new(root)).unwrap();
        let flat_names: Vec<&str> = flat
            .files
            .iter()
            .map(|f| f.original_name.as_str())
            .collect();
        assert_eq!(flat_names, vec![".gitignore", "a.pdf", "b.jpg"]);
        // siblings_by_dir must include the subdirectory "nested" as well.
        let root_siblings = flat.siblings_by_dir.get(root).unwrap();
        assert!(root_siblings.contains(&"nested".to_string()));

        // Recursive scan.
        let rec = scan_directory(&ScanOptions {
            root_dir: root.to_path_buf(),
            include_subfolders: true,
            include_hidden: false,
        })
        .unwrap();
        assert_eq!(rec.files.len(), 5);
        assert_eq!(rec.category_counts.get(&FileCategory::Images), Some(&1));
        assert_eq!(rec.category_counts.get(&FileCategory::Videos), Some(&1));
        assert_eq!(rec.category_counts.get(&FileCategory::Documents), Some(&1));
        assert_eq!(rec.category_counts.get(&FileCategory::Archives), Some(&1));
        assert_eq!(rec.category_counts.get(&FileCategory::Others), Some(&1));

        // Filter: None returns empty.
        let none_filtered = apply_filter(
            &rec.files,
            &FileFilter {
                categories: FilterSelection::None,
                extensions: FilterSelection::All,
            },
        );
        assert!(none_filtered.is_empty());

        // Filter: Only Archives + tar.gz.
        let mut cats = BTreeSet::new();
        cats.insert(FileCategory::Archives);
        let mut exts = BTreeSet::new();
        exts.insert("TAR.GZ".to_string());
        let arch_filtered = apply_filter(
            &rec.files,
            &FileFilter {
                categories: FilterSelection::Only(cats),
                extensions: FilterSelection::Only(exts),
            },
        );
        assert_eq!(arch_filtered.len(), 1);
        assert_eq!(arch_filtered[0].original_name, "archive.tar.gz");
    }

    #[cfg(windows)]
    #[test]
    fn skips_system_toggles_hidden_allows_hidden_root_and_captures_all_siblings() {
        let tmp = TempDir::new().unwrap();
        let hidden_root = tmp.path().join("hidden_root");
        fs::create_dir(&hidden_root).unwrap();
        // Mark root_dir itself hidden to verify depth == 0 is NEVER filtered out.
        set_windows_attrib(&hidden_root, "+H");

        let normal_file = hidden_root.join("visible.txt");
        let hidden_file = hidden_root.join("secret.txt");
        let system_file = hidden_root.join("sysfile.dat");
        let hidden_dir = hidden_root.join("hidden_sub");
        fs::create_dir(&hidden_dir).unwrap();
        let inside_hidden_dir = hidden_dir.join("deep.txt");

        File::create(&normal_file).unwrap();
        File::create(&hidden_file).unwrap();
        File::create(&system_file).unwrap();
        File::create(&inside_hidden_dir).unwrap();

        set_windows_attrib(&hidden_file, "+H");
        set_windows_attrib(&system_file, "+S");
        set_windows_attrib(&hidden_dir, "+H");

        // Default: include_hidden = false.
        let res_no_hidden = scan_directory(&ScanOptions {
            root_dir: hidden_root.clone(),
            include_subfolders: true,
            include_hidden: false,
        })
        .unwrap();

        let names: Vec<&str> = res_no_hidden
            .files
            .iter()
            .map(|f| f.original_name.as_str())
            .collect();
        assert_eq!(names, vec!["visible.txt"]);
        assert_eq!(res_no_hidden.skipped_system_count, 1);
        assert_eq!(res_no_hidden.skipped_hidden_count, 2); // secret.txt + hidden_sub

        // siblings_by_dir MUST still contain ALL immediate entries (including hidden/system/dir).
        let siblings = res_no_hidden.siblings_by_dir.get(&hidden_root).unwrap();
        assert!(siblings.contains(&"visible.txt".to_string()));
        assert!(siblings.contains(&"secret.txt".to_string()));
        assert!(siblings.contains(&"sysfile.dat".to_string()));
        assert!(siblings.contains(&"hidden_sub".to_string()));

        // With include_hidden = true: hidden file and hidden_sub/deep.txt appear, system still skipped.
        let res_with_hidden = scan_directory(&ScanOptions {
            root_dir: hidden_root.clone(),
            include_subfolders: true,
            include_hidden: true,
        })
        .unwrap();
        let names_with_hidden: Vec<&str> = res_with_hidden
            .files
            .iter()
            .map(|f| f.original_name.as_str())
            .collect();
        assert!(names_with_hidden.contains(&"visible.txt"));
        assert!(names_with_hidden.contains(&"secret.txt"));
        assert!(names_with_hidden.contains(&"deep.txt"));
        assert!(!names_with_hidden.contains(&"sysfile.dat"));
        assert_eq!(res_with_hidden.skipped_system_count, 1);

        // Clear attributes so TempDir cleanup succeeds reliably on Windows.
        set_windows_attrib(&system_file, "-S");
        set_windows_attrib(&hidden_file, "-H");
        set_windows_attrib(&hidden_dir, "-H");
        set_windows_attrib(&hidden_root, "-H");
    }

    #[cfg(windows)]
    #[test]
    fn skips_symlinks_without_following_when_permitted() {
        use std::os::windows::fs::symlink_file;

        let tmp = TempDir::new().unwrap();
        let root = tmp.path();
        let target = root.join("real.txt");
        File::create(&target).unwrap();

        let link = root.join("link.txt");
        if let Err(err) = symlink_file(&target, &link) {
            // Standard non-elevated Windows accounts without Developer Mode return
            // ERROR_PRIVILEGE_NOT_HELD (1314). Gracefully skip symlink assertion in that case.
            if err.raw_os_error() == Some(1314) {
                return;
            }
            panic!("unexpected symlink error: {err}");
        }

        let res = scan_directory(&ScanOptions::new(root)).unwrap();
        let names: Vec<&str> = res.files.iter().map(|f| f.original_name.as_str()).collect();
        assert_eq!(names, vec!["real.txt"]);
        assert_eq!(res.skipped_symlink_count, 1);
        // Symlink name is still captured in siblings_by_dir for collision safety.
        let siblings = res.siblings_by_dir.get(root).unwrap();
        assert!(siblings.contains(&"link.txt".to_string()));
    }
}
