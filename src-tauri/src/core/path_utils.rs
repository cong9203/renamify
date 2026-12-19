//! Windows extended-length (`\\?\`) path normalization and filename safety helpers.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::Duration;

use serde::Serialize;
use uuid::Uuid;

use crate::core::error::{CoreError, ValidationError};

/// Maximum UTF-16 code units allowed in a single Windows filename component.
pub const MAX_WINDOWS_FILENAME_UTF16: usize = 255;

/// Compound archive extensions matched case-insensitively (with leading dot).
const COMPOUND_EXTENSIONS: &[&str] = &[
    ".tar.gz",
    ".tar.bz2",
    ".tar.xz",
    ".tar.zst",
    ".tar.lz",
    ".tar.lzma",
    ".tar.sz",
    ".tar.br",
    ".tar.z",
];

/// Windows reserved DOS device names (case-insensitive).
const RESERVED_DEVICE_NAMES: &[&str] = &[
    "CON", "PRN", "AUX", "NUL", "COM1", "COM2", "COM3", "COM4", "COM5", "COM6", "COM7", "COM8",
    "COM9", "LPT1", "LPT2", "LPT3", "LPT4", "LPT5", "LPT6", "LPT7", "LPT8", "LPT9",
];

/// Normalizes an absolute Windows path lexically (without requiring the path to exist on disk)
/// and prepends the extended-length prefix (`\\?\` or `\\?\UNC\`).
///
/// - Already-prefixed `\\?\` or `\\.\` paths are returned unchanged (no double-prefixing).
/// - Standard drive paths (`C:\...` or `C:/...`) are lexically normalized (`/` → `\`, redundant
///   separators collapsed, `.` and `..` resolved) and returned as `\\?\C:\...`.
/// - UNC paths (`\\server\share\...` or `//server/share/...`) are lexically normalized and
///   returned as `\\?\UNC\server\share\...`.
/// - Relative paths are returned unchanged.
pub fn to_extended_length_path(path: &Path) -> PathBuf {
    let raw = path.to_string_lossy();

    // Never double-prefix verbatim or device paths.
    if raw.starts_with(r"\\?\") || raw.starts_with(r"\\.\") {
        return path.to_path_buf();
    }

    // Normalize all forward slashes to backslashes before inspecting prefixes.
    let unified = raw.replace('/', "\\");

    // Handle UNC paths: \\server\share\...
    if let Some(rest) = unified.strip_prefix(r"\\") {
        let mut parts = rest.split('\\').filter(|s| !s.is_empty());
        if let (Some(server), Some(share)) = (parts.next(), parts.next()) {
            let normalized_tail = normalize_segments(parts);
            let mut result = format!(r"\\?\UNC\{server}\{share}");
            if !normalized_tail.is_empty() {
                result.push('\\');
                result.push_str(&normalized_tail.join("\\"));
            }
            return PathBuf::from(result);
        }
        return path.to_path_buf();
    }

    // Handle drive-letter absolute paths: C:\...
    let bytes = unified.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && bytes[2] == b'\\' {
        let drive = &unified[..2];
        let rest = &unified[3..];
        let normalized_tail = normalize_segments(rest.split('\\').filter(|s| !s.is_empty()));
        let mut result = format!(r"\\?\{drive}\");
        if !normalized_tail.is_empty() {
            result.push_str(&normalized_tail.join("\\"));
        }
        return PathBuf::from(result);
    }

    // Relative or unrecognized paths are returned unchanged.
    path.to_path_buf()
}

/// Lexically resolves `.` and `..` segments against a fixed root (clamping `..` at root).
fn normalize_segments<'a>(segments: impl Iterator<Item = &'a str>) -> Vec<&'a str> {
    let mut stack: Vec<&'a str> = Vec::new();
    for seg in segments {
        match seg {
            "" | "." => {}
            ".." => {
                stack.pop();
            }
            normal => stack.push(normal),
        }
    }
    stack
}

/// Validates a single Windows filename component (no path separators).
pub fn validate_filename(name: &str) -> Result<(), ValidationError> {
    if name.is_empty() || name.trim().is_empty() {
        return Err(ValidationError::EmptyOrWhitespace);
    }

    for ch in name.chars() {
        let code = ch as u32;
        if code <= 0x1F {
            return Err(ValidationError::ControlCharacter(code));
        }
        if matches!(ch, '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*') {
            return Err(ValidationError::ForbiddenCharacter(ch));
        }
    }

    if name.ends_with('.') || name.ends_with(' ') {
        return Err(ValidationError::TrailingDotOrSpace);
    }

    let utf16_len = name.encode_utf16().count();
    if utf16_len > MAX_WINDOWS_FILENAME_UTF16 {
        return Err(ValidationError::TooLong {
            max: MAX_WINDOWS_FILENAME_UTF16,
            actual: utf16_len,
        });
    }

    // Check reserved Windows device names before the first dot (trimming trailing spaces before
    // the dot as Windows treats names like "CON .txt" as reserved).
    let base = name.split('.').next().unwrap_or(name).trim_end_matches(' ');
    let upper = base.to_ascii_uppercase();
    if RESERVED_DEVICE_NAMES.contains(&upper.as_str()) {
        return Err(ValidationError::ReservedDeviceName(base.to_string()));
    }

    Ok(())
}

/// Validates an optional Mode 1 prefix. An empty prefix is allowed.
pub fn validate_prefix(prefix: &str) -> Result<(), ValidationError> {
    if prefix.is_empty() {
        return Ok(());
    }
    validate_filename(prefix)
}

/// Splits a filename into `(stem, extension)` while:
/// - Preserving original extension casing.
/// - Recognizing compound archive extensions case-insensitively (e.g. `.tar.gz`, `.tar.bz2`,
///   `.tar.xz`, `.tar.zst`, `.tar.lz`, `.tar.lzma`, `.tar.sz`, `.tar.br`, `.tar.z`).
/// - Keeping dotfiles like `.gitignore` or `.env` intact as `(filename, "")`, while splitting
///   `.config.tar.gz` into `(".config", "tar.gz")`.
///
/// The returned `extension` does NOT include a leading dot (and is `""` when extensionless).
pub fn split_stem_and_extension(filename: &str) -> (&str, &str) {
    let lower = filename.to_ascii_lowercase();

    for compound in COMPOUND_EXTENSIONS {
        if lower.ends_with(compound) {
            let ext_with_dot_len = compound.len();
            let split_at = filename.len() - ext_with_dot_len;
            // Require at least one character before the compound extension so a literal
            // dotfile named ".tar.gz" stays intact as a stem.
            if split_at == 0 {
                return (filename, "");
            }
            return (&filename[..split_at], &filename[split_at + 1..]);
        }
    }

    match filename.rfind('.') {
        // No dot, leading dotfile (".gitignore"), or trailing dot ("foo.") -> no extension.
        None | Some(0) => (filename, ""),
        Some(idx) if idx == filename.len() - 1 => (filename, ""),
        Some(idx) => (&filename[..idx], &filename[idx + 1..]),
    }
}

/// Joins a stem and extension (without leading dot), omitting the dot when `extension` is empty.
pub fn join_stem_and_extension(stem: &str, extension: &str) -> String {
    if extension.is_empty() {
        stem.to_string()
    } else {
        format!("{stem}.{extension}")
    }
}

/// Produces a Unicode-aware lowercase comparison key for per-folder Windows collision checks.
pub fn case_insensitive_key(name: &str) -> String {
    name.to_lowercase()
}

/// Checks whether a path exists on disk using `\\?\` extended-length normalization and
/// `fs::symlink_metadata` (does not follow symlinks).
///
/// Returns `Ok(false)` only when the OS reports `ErrorKind::NotFound`; unexpected I/O errors
/// (such as permission errors) are propagated so callers never falsely treat an unreadable
/// destination as unoccupied.
pub(crate) fn path_exists_verbatim(path: &Path) -> io::Result<bool> {
    let ext = to_extended_length_path(path);
    match fs::symlink_metadata(&ext) {
        Ok(_) => Ok(true),
        Err(err) if err.kind() == io::ErrorKind::NotFound => Ok(false),
        Err(err) => Err(err),
    }
}

/// Atomically writes a JSON value to `dir/file_name` by writing to a unique sibling temporary
/// file in `dir`, flushing and syncing it to disk, closing it, and replacing the target file.
///
/// Uses `std::fs::rename` (`MoveFileExW` with `MOVEFILE_REPLACE_EXISTING` on Windows) strictly
/// for atomic config/journal replacement.
pub(crate) fn atomic_write_json<T: Serialize>(
    dir: &Path,
    file_name: &str,
    value: &T,
) -> Result<(), CoreError> {
    let ext_dir = to_extended_length_path(dir);
    fs::create_dir_all(&ext_dir).map_err(|source| CoreError::Io {
        path: dir.display().to_string(),
        source,
    })?;

    let target_path = dir.join(file_name);
    let ext_target = to_extended_length_path(&target_path);

    let payload = serde_json::to_vec_pretty(value).map_err(|err| CoreError::Serialization {
        path: target_path.display().to_string(),
        message: err.to_string(),
    })?;

    let temp_name = format!(".{file_name}.{}.tmp", Uuid::new_v4().simple());
    let temp_path = dir.join(temp_name);
    let ext_temp = to_extended_length_path(&temp_path);

    let write_result = (|| -> io::Result<()> {
        let mut file = File::create(&ext_temp)?;
        file.write_all(&payload)?;
        file.flush()?;
        file.sync_all()?;
        Ok(())
    })();

    if let Err(source) = write_result {
        let _ = fs::remove_file(&ext_temp);
        return Err(CoreError::Io {
            path: target_path.display().to_string(),
            source,
        });
    }

    // Retry briefly on transient Windows antivirus/indexer locks during atomic replace.
    let mut last_err: Option<io::Error> = None;
    for attempt in 0..3 {
        match fs::rename(&ext_temp, &ext_target) {
            Ok(()) => return Ok(()),
            Err(err) => {
                let is_transient_lock = err.kind() == io::ErrorKind::PermissionDenied
                    || matches!(err.raw_os_error(), Some(5 | 32));
                last_err = Some(err);
                if is_transient_lock && attempt < 2 {
                    std::thread::sleep(Duration::from_millis(10));
                    continue;
                }
                break;
            }
        }
    }

    let _ = fs::remove_file(&ext_temp);
    Err(CoreError::Io {
        path: target_path.display().to_string(),
        source: last_err.unwrap_or_else(|| io::Error::other("atomic rename failed")),
    })
}

/// Safely renames `src` to `dst` using `\\?\` extended-length paths while strictly refusing
/// to overwrite an existing destination entry.
///
/// - Pre-checks `dst` with `symlink_metadata`.
/// - On Windows, calls `kernel32::MoveFileExW(src, dst, 0)` (omitting `MOVEFILE_REPLACE_EXISTING`)
///   for kernel-level atomic no-overwrite guarantees, mapping both `ERROR_ALREADY_EXISTS` (183)
///   and `ERROR_FILE_EXISTS` (80) to `io::ErrorKind::AlreadyExists`.
pub(crate) fn rename_no_replace(src: &Path, dst: &Path) -> io::Result<()> {
    let ext_src = to_extended_length_path(src);
    let ext_dst = to_extended_length_path(dst);

    match fs::symlink_metadata(&ext_dst) {
        Ok(_) => {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "Destination file already exists",
            ));
        }
        Err(err) if err.kind() == io::ErrorKind::NotFound => {}
        Err(err) => return Err(err),
    }

    rename_no_replace_os(&ext_src, &ext_dst)
}

#[cfg(windows)]
fn encode_wide_null_terminated(path: &Path) -> io::Result<Vec<u16>> {
    use std::os::windows::ffi::OsStrExt;

    let mut wide: Vec<u16> = path.as_os_str().encode_wide().collect();
    if wide.contains(&0) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "Path contains an interior NUL character",
        ));
    }
    wide.push(0);
    Ok(wide)
}

#[cfg(windows)]
fn rename_no_replace_os(ext_src: &Path, ext_dst: &Path) -> io::Result<()> {
    const ERROR_FILE_EXISTS: i32 = 80;
    const ERROR_ALREADY_EXISTS: i32 = 183;

    #[link(name = "kernel32")]
    extern "system" {
        fn MoveFileExW(
            lp_existing_file_name: *const u16,
            lp_new_file_name: *const u16,
            dw_flags: u32,
        ) -> i32;
    }

    let src_wide = encode_wide_null_terminated(ext_src)?;
    let dst_wide = encode_wide_null_terminated(ext_dst)?;

    // SAFETY: Both `src_wide` and `dst_wide` are valid, non-null, NUL-terminated UTF-16
    // slices that outlive the synchronous Win32 `MoveFileExW` call. Passing `dw_flags = 0`
    // omits `MOVEFILE_REPLACE_EXISTING` and `MOVEFILE_COPY_ALLOWED`.
    let rc = unsafe { MoveFileExW(src_wide.as_ptr(), dst_wide.as_ptr(), 0) };
    if rc != 0 {
        return Ok(());
    }

    let os_err = io::Error::last_os_error();
    if matches!(
        os_err.raw_os_error(),
        Some(ERROR_ALREADY_EXISTS | ERROR_FILE_EXISTS)
    ) {
        return Err(io::Error::new(
            io::ErrorKind::AlreadyExists,
            "Destination file already exists",
        ));
    }
    Err(os_err)
}

#[cfg(not(windows))]
fn rename_no_replace_os(ext_src: &Path, ext_dst: &Path) -> io::Result<()> {
    fs::rename(ext_src, ext_dst)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extended_length_normalizes_drive_paths_lexically() {
        let p = Path::new(r"C:/Users//dev/./docs/../notes/file.txt");
        assert_eq!(
            to_extended_length_path(p),
            PathBuf::from(r"\\?\C:\Users\dev\notes\file.txt")
        );

        // Clamps parent traversal at drive root.
        let clamped = Path::new(r"C:\a\..\..\b\c.txt");
        assert_eq!(
            to_extended_length_path(clamped),
            PathBuf::from(r"\\?\C:\b\c.txt")
        );

        // Drive root itself.
        assert_eq!(
            to_extended_length_path(Path::new(r"C:\")),
            PathBuf::from(r"\\?\C:\")
        );
    }

    #[test]
    fn extended_length_normalizes_unc_paths_lexically() {
        let unc = Path::new(r"\\server\share\dir\..\sub\.\file.txt");
        assert_eq!(
            to_extended_length_path(unc),
            PathBuf::from(r"\\?\UNC\server\share\sub\file.txt")
        );

        let unc_slashes = Path::new("//server/share//a/b/../c.txt");
        assert_eq!(
            to_extended_length_path(unc_slashes),
            PathBuf::from(r"\\?\UNC\server\share\a\c.txt")
        );
    }

    #[test]
    fn extended_length_does_not_double_prefix_or_modify_relative() {
        let prefixed = Path::new(r"\\?\C:\already\prefixed.txt");
        assert_eq!(to_extended_length_path(prefixed), prefixed);

        let prefixed_unc = Path::new(r"\\?\UNC\server\share\file.txt");
        assert_eq!(to_extended_length_path(prefixed_unc), prefixed_unc);

        let relative = Path::new(r"relative\folder\file.txt");
        assert_eq!(to_extended_length_path(relative), relative);
    }

    #[test]
    fn validate_filename_rejects_invalid_windows_names() {
        assert_eq!(
            validate_filename(""),
            Err(ValidationError::EmptyOrWhitespace)
        );
        assert_eq!(
            validate_filename("   "),
            Err(ValidationError::EmptyOrWhitespace)
        );

        for bad in ['<', '>', ':', '"', '/', '\\', '|', '?', '*'] {
            let name = format!("file{bad}name.txt");
            assert_eq!(
                validate_filename(&name),
                Err(ValidationError::ForbiddenCharacter(bad))
            );
        }

        assert_eq!(
            validate_filename("bad\x01name.txt"),
            Err(ValidationError::ControlCharacter(1))
        );
        assert_eq!(
            validate_filename("trailing."),
            Err(ValidationError::TrailingDotOrSpace)
        );
        assert_eq!(
            validate_filename("trailing "),
            Err(ValidationError::TrailingDotOrSpace)
        );

        for reserved in [
            "CON",
            "con.txt",
            "Nul.tar.gz",
            "COM1",
            "lpt9.log",
            "AUX .txt",
        ] {
            assert!(
                matches!(
                    validate_filename(reserved),
                    Err(ValidationError::ReservedDeviceName(_))
                ),
                "expected reserved device error for {reserved}"
            );
        }

        let too_long = "a".repeat(256);
        assert_eq!(
            validate_filename(&too_long),
            Err(ValidationError::TooLong {
                max: 255,
                actual: 256
            })
        );
    }

    #[test]
    fn validate_filename_and_prefix_accept_valid_names() {
        assert!(validate_filename("photo_001.jpg").is_ok());
        assert!(validate_filename("Tài liệu Việt Nam.pdf").is_ok());
        assert!(validate_filename("console.txt").is_ok());
        assert!(validate_filename("COM10.txt").is_ok());
        assert!(validate_prefix("").is_ok());
        assert!(validate_prefix("IMG").is_ok());
        assert!(validate_prefix("CON").is_err());
    }

    #[test]
    fn split_stem_and_extension_handles_compound_and_dotfiles() {
        assert_eq!(split_stem_and_extension("photo.JPG"), ("photo", "JPG"));
        assert_eq!(
            split_stem_and_extension("archive.tar.gz"),
            ("archive", "tar.gz")
        );
        assert_eq!(
            split_stem_and_extension("backup.TAR.BZ2"),
            ("backup", "TAR.BZ2")
        );
        assert_eq!(
            split_stem_and_extension("data.tar.zst"),
            ("data", "tar.zst")
        );
        assert_eq!(
            split_stem_and_extension("pkg.tar.lzma"),
            ("pkg", "tar.lzma")
        );
        assert_eq!(split_stem_and_extension(".gitignore"), (".gitignore", ""));
        assert_eq!(split_stem_and_extension(".env"), (".env", ""));
        assert_eq!(
            split_stem_and_extension(".config.tar.gz"),
            (".config", "tar.gz")
        );
        assert_eq!(split_stem_and_extension(".tar.gz"), (".tar.gz", ""));
        assert_eq!(split_stem_and_extension("README"), ("README", ""));
    }

    #[test]
    fn join_and_case_insensitive_key_work() {
        assert_eq!(join_stem_and_extension("note", "txt"), "note.txt");
        assert_eq!(join_stem_and_extension("README", ""), "README");
        assert_eq!(case_insensitive_key("ĐỒNG_HỒ.JPG"), "đồng_hồ.jpg");
    }
}
