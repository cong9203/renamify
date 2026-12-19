//! Rename planning for Modes 1–3 and per-folder case-insensitive collision resolution.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::path::PathBuf;

use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};
use unicode_segmentation::UnicodeSegmentation;

use crate::core::error::{CoreError, ValidationError};
use crate::core::models::{
    CaseStyle, CollisionHandling, NumericScope, PlanStatus, PlannedItem, PlannerSettings,
    RandomSuffixCase, RandomizeStrategy, RenameMode, RenamePlan, ScannedFile, SkipReason,
};
use crate::core::path_utils::{
    case_insensitive_key, join_stem_and_extension, split_stem_and_extension, validate_filename,
    validate_prefix,
};

const LOWER_ALPHA: &[u8] = b"abcdefghijklmnopqrstuvwxyz";
const LOWER_ALPHANUM: &[u8] = b"abcdefghijklmnopqrstuvwxyz0123456789";

/// Minor words kept lowercase in `CaseStyle::TitleCase` unless first, last, or following
/// major punctuation.
const TITLE_CASE_MINOR_WORDS: &[&str] = &[
    "a", "an", "the", "and", "but", "or", "nor", "for", "yet", "so", "as", "at", "by", "in", "of",
    "off", "on", "per", "to", "up", "via", "with", "from", "into", "onto", "over",
];

/// Builds a pure, deterministic rename plan without mutating any files on disk.
///
/// `siblings_by_dir` should contain all existing immediate entry names per parent folder
/// (as returned by `scanner::scan_directory`) so collision checks account for untouched
/// siblings, hidden/system files, symlinks, and subdirectories.
pub fn build_plan(
    files: &[ScannedFile],
    siblings_by_dir: &BTreeMap<PathBuf, Vec<String>>,
    mode: &RenameMode,
    settings: &PlannerSettings,
) -> Result<RenamePlan, CoreError> {
    if files.is_empty() {
        return Ok(RenamePlan {
            items: Vec::new(),
            pending_count: 0,
            skipped_noop_count: 0,
            skipped_collision_count: 0,
            invalid_count: 0,
        });
    }

    // Pre-validate mode parameters before generating any targets.
    if let RenameMode::Randomize {
        prefix, strategy, ..
    } = mode
    {
        validate_prefix(prefix)?;
        match *strategy {
            RandomizeStrategy::NumericOnly => {}
            RandomizeStrategy::Alphanumeric { length }
            | RandomizeStrategy::Alphabetical { length } => {
                if !(2..=5).contains(&length) {
                    return Err(CoreError::InvalidStrategyParam(format!(
                        "Suffix length must be between 2 and 5 (got {length})"
                    )));
                }
            }
        }
    }

    // Step 1: Generate raw target stems for all files in input order.
    let raw_stems: Vec<String> = match mode {
        RenameMode::Randomize {
            prefix,
            strategy,
            seed,
        } => generate_random_stems(files, prefix, *strategy, *seed, settings)?,
        RenameMode::CleanDots { normalize_spaces } => files
            .iter()
            .map(|f| clean_dots_stem(&f.stem, *normalize_spaces))
            .collect(),
        RenameMode::CaseConvert { style } => files
            .iter()
            .map(|f| convert_case_stem(&f.stem, *style))
            .collect(),
    };

    // Step 2: Validate raw targets and identify No-ops.
    let mut target_names: Vec<String> = Vec::with_capacity(files.len());
    let mut statuses: Vec<PlanStatus> = Vec::with_capacity(files.len());
    let mut collision_resolved: Vec<bool> = vec![false; files.len()];

    for (file, raw_stem) in files.iter().zip(raw_stems.iter()) {
        if raw_stem.is_empty() || raw_stem.trim().is_empty() {
            target_names.push(file.original_name.clone());
            statuses.push(PlanStatus::Invalid(ValidationError::EmptyOrWhitespace));
            continue;
        }

        let candidate = join_stem_and_extension(raw_stem, &file.extension);
        if let Err(err) = validate_filename(&candidate) {
            target_names.push(candidate);
            statuses.push(PlanStatus::Invalid(err));
            continue;
        }

        // Exact byte-for-byte match is a No-op. Case-only differences (e.g. photo.jpg -> PHOTO.jpg)
        // are NOT No-ops and proceed as Pending (safe under Milestone 3's 2-pass UUID rename).
        if candidate == file.original_name {
            target_names.push(candidate);
            statuses.push(PlanStatus::Skipped(SkipReason::NoOp));
            continue;
        }

        target_names.push(candidate);
        statuses.push(PlanStatus::Pending);
    }

    // Step 3: Per-folder case-insensitive collision resolution.
    let mut indices_by_dir: BTreeMap<PathBuf, Vec<usize>> = BTreeMap::new();
    for (idx, file) in files.iter().enumerate() {
        indices_by_dir
            .entry(file.parent_dir.clone())
            .or_default()
            .push(idx);
    }

    for (dir, indices) in indices_by_dir {
        resolve_folder_collisions(
            &dir,
            &indices,
            files,
            siblings_by_dir,
            settings.collision_handling,
            &mut target_names,
            &mut statuses,
            &mut collision_resolved,
        );
    }

    // Step 4: Assemble final RenamePlan and summary counts.
    let mut items = Vec::with_capacity(files.len());
    let mut pending_count = 0usize;
    let mut skipped_noop_count = 0usize;
    let mut skipped_collision_count = 0usize;
    let mut invalid_count = 0usize;

    for (idx, file) in files.iter().enumerate() {
        let status = statuses[idx].clone();
        match status {
            PlanStatus::Pending => pending_count += 1,
            PlanStatus::Skipped(SkipReason::NoOp) => skipped_noop_count += 1,
            PlanStatus::Skipped(SkipReason::Collision) => skipped_collision_count += 1,
            PlanStatus::Invalid(_) => invalid_count += 1,
        }

        let target_name = target_names[idx].clone();
        let target_path = file.parent_dir.join(&target_name);
        items.push(PlannedItem {
            original_path: file.original_path.clone(),
            parent_dir: file.parent_dir.clone(),
            original_name: file.original_name.clone(),
            target_name,
            target_path,
            status,
            collision_resolved: collision_resolved[idx],
        });
    }

    Ok(RenamePlan {
        items,
        pending_count,
        skipped_noop_count,
        skipped_collision_count,
        invalid_count,
    })
}

/// Generates Mode 1 stems (`{prefix}_{suffix}` or `{suffix}`) for all files.
fn generate_random_stems(
    files: &[ScannedFile],
    prefix: &str,
    strategy: RandomizeStrategy,
    seed: Option<u64>,
    settings: &PlannerSettings,
) -> Result<Vec<String>, CoreError> {
    let mut rng = match seed {
        Some(s) => StdRng::seed_from_u64(s),
        None => StdRng::from_os_rng(),
    };

    let mut stems = vec![String::new(); files.len()];

    match strategy {
        RandomizeStrategy::NumericOnly => match settings.numeric_scope {
            NumericScope::Global => {
                let n = files.len();
                let width = n.to_string().len();
                let mut numbers: Vec<usize> = (1..=n).collect();
                numbers.shuffle(&mut rng);
                for (idx, num) in numbers.into_iter().enumerate() {
                    let suffix = format!("{num:0width$}");
                    stems[idx] = format_prefixed_stem(prefix, &suffix);
                }
            }
            NumericScope::PerFolder => {
                let mut by_dir: BTreeMap<&PathBuf, Vec<usize>> = BTreeMap::new();
                for (idx, file) in files.iter().enumerate() {
                    by_dir.entry(&file.parent_dir).or_default().push(idx);
                }
                for indices in by_dir.into_values() {
                    let n = indices.len();
                    let width = n.to_string().len();
                    let mut numbers: Vec<usize> = (1..=n).collect();
                    numbers.shuffle(&mut rng);
                    for (idx, num) in indices.into_iter().zip(numbers) {
                        let suffix = format!("{num:0width$}");
                        stems[idx] = format_prefixed_stem(prefix, &suffix);
                    }
                }
            }
        },
        RandomizeStrategy::Alphanumeric { length } => {
            generate_charset_stems(
                files,
                prefix,
                LOWER_ALPHANUM,
                length,
                settings.random_suffix_case,
                &mut rng,
                &mut stems,
            )?;
        }
        RandomizeStrategy::Alphabetical { length } => {
            generate_charset_stems(
                files,
                prefix,
                LOWER_ALPHA,
                length,
                settings.random_suffix_case,
                &mut rng,
                &mut stems,
            )?;
        }
    }

    Ok(stems)
}

/// Generates case-insensitively unique `Alphanumeric` or `Alphabetical` suffixes per parent folder.
///
/// Capacity is computed strictly from the **case-insensitive** alphabet size (`26^length` or
/// `36^length`, even under `RandomSuffixCase::Mixed`) so generation can never spin or loop
/// infinitely on Windows.
fn generate_charset_stems(
    files: &[ScannedFile],
    prefix: &str,
    canonical_alphabet: &[u8],
    length: u8,
    suffix_case: RandomSuffixCase,
    rng: &mut StdRng,
    out_stems: &mut [String],
) -> Result<(), CoreError> {
    let base = canonical_alphabet.len();
    let capacity = base
        .checked_pow(u32::from(length))
        .ok_or_else(|| CoreError::InvalidStrategyParam("Suffix capacity overflow".to_string()))?;

    let mut by_dir: BTreeMap<&PathBuf, Vec<usize>> = BTreeMap::new();
    for (idx, file) in files.iter().enumerate() {
        by_dir.entry(&file.parent_dir).or_default().push(idx);
    }

    for (dir, indices) in by_dir {
        if indices.len() > capacity {
            return Err(CoreError::InvalidStrategyParam(format!(
                "Folder '{}' has {} files, exceeding case-insensitive suffix capacity {} ({}^{})",
                dir.display(),
                indices.len(),
                capacity,
                base,
                length
            )));
        }

        // High-occupancy path (>= 50% capacity): shuffle the canonical index space directly
        // to guarantee O(capacity) termination with zero collision retries.
        if indices.len().saturating_mul(2) >= capacity {
            let mut pool: Vec<usize> = (0..capacity).collect();
            pool.shuffle(rng);
            for (file_idx, code) in indices.into_iter().zip(pool) {
                let canonical = encode_base(code, canonical_alphabet, usize::from(length));
                let cased = apply_suffix_case(&canonical, suffix_case, rng);
                out_stems[file_idx] = format_prefixed_stem(prefix, &cased);
            }
        } else {
            // Low-occupancy path: sample randomly and track canonical lowercase keys per folder.
            let mut used: HashSet<String> = HashSet::with_capacity(indices.len());
            for file_idx in indices {
                loop {
                    let mut canonical = String::with_capacity(usize::from(length));
                    for _ in 0..length {
                        let ch = canonical_alphabet[rng.random_range(0..base)] as char;
                        canonical.push(ch);
                    }
                    if used.insert(canonical.clone()) {
                        let cased = apply_suffix_case(&canonical, suffix_case, rng);
                        out_stems[file_idx] = format_prefixed_stem(prefix, &cased);
                        break;
                    }
                }
            }
        }
    }

    Ok(())
}

fn encode_base(mut value: usize, alphabet: &[u8], length: usize) -> String {
    let base = alphabet.len();
    let mut buf = vec![alphabet[0]; length];
    for pos in (0..length).rev() {
        buf[pos] = alphabet[value % base];
        value /= base;
    }
    String::from_utf8(buf).expect("ASCII alphabet")
}

fn apply_suffix_case(canonical: &str, suffix_case: RandomSuffixCase, rng: &mut StdRng) -> String {
    match suffix_case {
        RandomSuffixCase::Lowercase => canonical.to_string(),
        RandomSuffixCase::Uppercase => canonical.to_ascii_uppercase(),
        RandomSuffixCase::Mixed => canonical
            .chars()
            .map(|ch| {
                if ch.is_ascii_alphabetic() && rng.random_bool(0.5) {
                    ch.to_ascii_uppercase()
                } else {
                    ch
                }
            })
            .collect(),
    }
}

fn format_prefixed_stem(prefix: &str, suffix: &str) -> String {
    if prefix.is_empty() {
        suffix.to_string()
    } else {
        format!("{prefix}_{suffix}")
    }
}

/// Mode 2: replaces `.`, `-`, and `_` in the stem with a single space, optionally collapsing
/// consecutive spaces and trimming leading/trailing spaces without altering other characters.
fn clean_dots_stem(stem: &str, normalize_spaces: bool) -> String {
    let replaced: String = stem
        .chars()
        .map(|ch| match ch {
            '.' | '-' | '_' => ' ',
            other => other,
        })
        .collect();

    if !normalize_spaces {
        return replaced;
    }

    let mut collapsed = String::with_capacity(replaced.len());
    let mut prev_space = false;
    for ch in replaced.trim_matches(' ').chars() {
        if ch == ' ' {
            if !prev_space {
                collapsed.push(' ');
                prev_space = true;
            }
        } else {
            collapsed.push(ch);
            prev_space = false;
        }
    }
    collapsed
}

/// Mode 3: converts the stem using one of the exact 5 supported case styles while preserving
/// Unicode and Vietnamese diacritics cleanly via grapheme cluster segmentation.
fn convert_case_stem(stem: &str, style: CaseStyle) -> String {
    match style {
        CaseStyle::LowerCase => stem.to_lowercase(),
        CaseStyle::UpperCase => stem.to_uppercase(),
        CaseStyle::SentenceCase => to_sentence_case(stem),
        CaseStyle::CapitalizedCase => to_capitalized_case(stem),
        CaseStyle::TitleCase => to_title_case(stem),
    }
}

/// Uppercases a single grapheme cluster while preserving any combining diacritical marks.
fn uppercase_grapheme(grapheme: &str) -> String {
    grapheme.to_uppercase()
}

fn is_alphabetic_grapheme(grapheme: &str) -> bool {
    grapheme.chars().any(char::is_alphabetic)
}

fn is_word_grapheme(grapheme: &str) -> bool {
    grapheme.chars().any(char::is_alphanumeric)
}

fn to_sentence_case(stem: &str) -> String {
    let lowered = stem.to_lowercase();
    let mut out = String::with_capacity(lowered.len());
    let mut capitalize_next = true;
    let mut saw_sentence_end = false;

    for g in lowered.graphemes(true) {
        if capitalize_next && is_alphabetic_grapheme(g) {
            out.push_str(&uppercase_grapheme(g));
            capitalize_next = false;
            saw_sentence_end = false;
        } else {
            out.push_str(g);
            if matches!(g, "." | "!" | "?") {
                saw_sentence_end = true;
            } else if saw_sentence_end && g.chars().all(char::is_whitespace) {
                capitalize_next = true;
                saw_sentence_end = false;
            } else if is_word_grapheme(g) {
                saw_sentence_end = false;
            }
        }
    }
    out
}

/// Tokenizes a lowercased stem into alternating word and separator segments, keeping internal
/// apostrophes (`'` / `’`) attached to their word (e.g. `don't`, `o'neill`).
#[derive(Debug)]
struct Token {
    text: String,
    is_word: bool,
}

fn tokenize_words(lowered: &str) -> Vec<Token> {
    let graphemes: Vec<&str> = lowered.graphemes(true).collect();
    let mut tokens: Vec<Token> = Vec::new();
    let mut i = 0;

    while i < graphemes.len() {
        let g = graphemes[i];
        if is_word_grapheme(g) {
            let mut word = String::new();
            while i < graphemes.len() {
                let cur = graphemes[i];
                let is_internal_apostrophe = matches!(cur, "'" | "\u{2019}")
                    && i + 1 < graphemes.len()
                    && is_word_grapheme(graphemes[i + 1]);
                if is_word_grapheme(cur) || is_internal_apostrophe {
                    word.push_str(cur);
                    i += 1;
                } else {
                    break;
                }
            }
            tokens.push(Token {
                text: word,
                is_word: true,
            });
        } else {
            let mut sep = String::new();
            while i < graphemes.len() && !is_word_grapheme(graphemes[i]) {
                sep.push_str(graphemes[i]);
                i += 1;
            }
            tokens.push(Token {
                text: sep,
                is_word: false,
            });
        }
    }

    tokens
}

fn capitalize_word(word: &str) -> String {
    let mut out = String::with_capacity(word.len());
    let mut done = false;
    for g in word.graphemes(true) {
        if !done && is_alphabetic_grapheme(g) {
            out.push_str(&uppercase_grapheme(g));
            done = true;
        } else {
            out.push_str(g);
        }
    }
    out
}

fn to_capitalized_case(stem: &str) -> String {
    let lowered = stem.to_lowercase();
    let tokens = tokenize_words(&lowered);
    let mut out = String::with_capacity(lowered.len());
    for token in tokens {
        if token.is_word {
            out.push_str(&capitalize_word(&token.text));
        } else {
            out.push_str(&token.text);
        }
    }
    out
}

fn separator_triggers_title_cap(sep: &str) -> bool {
    sep.chars().any(|c| {
        matches!(
            c,
            ':' | ';' | '\u{2014}' | '.' | '!' | '?' | '(' | '[' | '"'
        )
    })
}

fn to_title_case(stem: &str) -> String {
    let lowered = stem.to_lowercase();
    let tokens = tokenize_words(&lowered);

    let first_word_idx = tokens.iter().position(|t| t.is_word);
    let last_word_idx = tokens.iter().rposition(|t| t.is_word);

    let mut out = String::with_capacity(lowered.len());
    for (idx, token) in tokens.iter().enumerate() {
        if !token.is_word {
            out.push_str(&token.text);
            continue;
        }

        let is_first = Some(idx) == first_word_idx;
        let is_last = Some(idx) == last_word_idx;
        let after_major_punct = idx > 0
            && !tokens[idx - 1].is_word
            && separator_triggers_title_cap(&tokens[idx - 1].text);

        let is_minor = TITLE_CASE_MINOR_WORDS.contains(&token.text.as_str());

        if is_first || is_last || after_major_punct || !is_minor {
            out.push_str(&capitalize_word(&token.text));
        } else {
            out.push_str(&token.text);
        }
    }
    out
}

/// Resolves per-folder case-insensitive collisions against both untouched existing siblings
/// (including hidden/system/subdirectories and non-moving batch items) and other batch targets.
#[allow(clippy::too_many_arguments)]
fn resolve_folder_collisions(
    dir: &PathBuf,
    indices: &[usize],
    files: &[ScannedFile],
    siblings_by_dir: &BTreeMap<PathBuf, Vec<String>>,
    handling: CollisionHandling,
    target_names: &mut [String],
    statuses: &mut [PlanStatus],
    collision_resolved: &mut [bool],
) {
    // Collect all existing entry keys in this folder (all siblings from scanner + all input files).
    let mut all_existing_keys: HashSet<String> = HashSet::new();
    if let Some(siblings) = siblings_by_dir.get(dir) {
        for name in siblings {
            all_existing_keys.insert(case_insensitive_key(name));
        }
    }
    for &idx in indices {
        all_existing_keys.insert(case_insensitive_key(&files[idx].original_name));
    }

    match handling {
        CollisionHandling::Skip => {
            // Fixpoint pass: any item that is NOT Pending (NoOp, Invalid, or Skipped(Collision))
            // keeps its original filename occupied on disk so no other Pending item may target it.
            loop {
                let mut occupied = all_existing_keys.clone();
                for &idx in indices {
                    if statuses[idx] == PlanStatus::Pending {
                        occupied.remove(&case_insensitive_key(&files[idx].original_name));
                    }
                }

                let mut claimed_targets: HashMap<String, usize> = HashMap::new();
                let mut changed = false;

                for &idx in indices {
                    if statuses[idx] != PlanStatus::Pending {
                        continue;
                    }
                    let target_key = case_insensitive_key(&target_names[idx]);
                    if occupied.contains(&target_key) || claimed_targets.contains_key(&target_key) {
                        statuses[idx] = PlanStatus::Skipped(SkipReason::Collision);
                        changed = true;
                    } else {
                        // First item in deterministic order claims this target name.
                        claimed_targets.insert(target_key, idx);
                    }
                }

                if !changed {
                    break;
                }
            }
        }
        CollisionHandling::AutoSuffix => {
            // Fixpoint loop handles the rare case where appending " (n)" exceeds 255 UTF-16 code
            // units and turns an item Invalid (keeping its original name occupied).
            let raw_targets: Vec<String> = indices
                .iter()
                .map(|&idx| target_names[idx].clone())
                .collect();

            loop {
                let mut occupied = all_existing_keys.clone();
                for &idx in indices {
                    if statuses[idx] == PlanStatus::Pending {
                        occupied.remove(&case_insensitive_key(&files[idx].original_name));
                    }
                }

                let mut claimed_targets: HashSet<String> = HashSet::new();
                let mut invalidated_any = false;

                for (&idx, raw_target) in indices.iter().zip(raw_targets.iter()) {
                    if statuses[idx] != PlanStatus::Pending {
                        continue;
                    }

                    let raw_key = case_insensitive_key(raw_target);
                    if !occupied.contains(&raw_key) && !claimed_targets.contains(&raw_key) {
                        target_names[idx] = raw_target.clone();
                        collision_resolved[idx] = false;
                        claimed_targets.insert(raw_key);
                        continue;
                    }

                    let (stem, ext) = split_stem_and_extension(raw_target);
                    let mut n: usize = 1;
                    loop {
                        let candidate = join_stem_and_extension(&format!("{stem} ({n})"), ext);
                        let cand_key = case_insensitive_key(&candidate);
                        if !occupied.contains(&cand_key) && !claimed_targets.contains(&cand_key) {
                            match validate_filename(&candidate) {
                                Ok(()) => {
                                    target_names[idx] = candidate;
                                    collision_resolved[idx] = true;
                                    claimed_targets.insert(cand_key);
                                }
                                Err(err) => {
                                    target_names[idx] = candidate;
                                    statuses[idx] = PlanStatus::Invalid(err);
                                    collision_resolved[idx] = false;
                                    invalidated_any = true;
                                }
                            }
                            break;
                        }
                        n += 1;
                    }
                }

                if !invalidated_any {
                    break;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::core::models::FileCategory;

    fn make_file(dir: &str, name: &str) -> ScannedFile {
        let (stem, ext) = split_stem_and_extension(name);
        let parent_dir = PathBuf::from(dir);
        ScannedFile {
            original_path: parent_dir.join(name),
            parent_dir,
            original_name: name.to_string(),
            stem: stem.to_string(),
            extension: ext.to_string(),
            category: FileCategory::Others,
            size_bytes: 0,
        }
    }

    fn siblings_map(entries: &[(&str, &[&str])]) -> BTreeMap<PathBuf, Vec<String>> {
        let mut map = BTreeMap::new();
        for (dir, names) in entries {
            map.insert(
                PathBuf::from(dir),
                names.iter().map(|s| (*s).to_string()).collect(),
            );
        }
        map
    }

    #[test]
    fn mode1_numeric_per_folder_vs_global_padding_and_seed() {
        // 10 files in dirA (padding 2), 2 files in dirB (padding 1) -> 12 total (global padding 2).
        let mut files = Vec::new();
        for i in 0..10 {
            files.push(make_file(r"C:\dirA", &format!("f{i}.jpg")));
        }
        files.push(make_file(r"C:\dirB", "x.png"));
        files.push(make_file(r"C:\dirB", "y.png"));

        let mode = RenameMode::Randomize {
            prefix: "IMG".to_string(),
            strategy: RandomizeStrategy::NumericOnly,
            seed: Some(42),
        };

        // PerFolder
        let plan_pf = build_plan(
            &files,
            &BTreeMap::new(),
            &mode,
            &PlannerSettings {
                numeric_scope: NumericScope::PerFolder,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(plan_pf.pending_count, 12);

        let dir_a_targets: HashSet<String> = plan_pf.items[..10]
            .iter()
            .map(|i| i.target_name.clone())
            .collect();
        for n in 1..=10 {
            assert!(dir_a_targets.contains(&format!("IMG_{n:02}.jpg")));
        }

        let dir_b_targets: HashSet<String> = plan_pf.items[10..]
            .iter()
            .map(|i| i.target_name.clone())
            .collect();
        assert!(dir_b_targets.contains("IMG_1.png"));
        assert!(dir_b_targets.contains("IMG_2.png"));

        // Global
        let plan_global = build_plan(
            &files,
            &BTreeMap::new(),
            &mode,
            &PlannerSettings {
                numeric_scope: NumericScope::Global,
                ..Default::default()
            },
        )
        .unwrap();
        let all_nums: HashSet<String> = plan_global
            .items
            .iter()
            .map(|i| {
                let (stem, _) = split_stem_and_extension(&i.target_name);
                stem.to_string()
            })
            .collect();
        for n in 1..=12 {
            assert!(all_nums.contains(&format!("IMG_{n:02}")));
        }

        // Determinism: same seed produces identical plan; different seed reshuffles.
        let plan_pf_repeat = build_plan(
            &files,
            &BTreeMap::new(),
            &mode,
            &PlannerSettings {
                numeric_scope: NumericScope::PerFolder,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(plan_pf, plan_pf_repeat);
    }

    #[test]
    fn mode1_validates_prefix_length_bounds_case_and_exhaustion() {
        let files = vec![make_file(r"C:\d", "a.txt"), make_file(r"C:\d", "b.txt")];

        // Invalid prefix (reserved Windows device name).
        let err = build_plan(
            &files,
            &BTreeMap::new(),
            &RenameMode::Randomize {
                prefix: "CON".to_string(),
                strategy: RandomizeStrategy::NumericOnly,
                seed: Some(1),
            },
            &PlannerSettings::default(),
        )
        .unwrap_err();
        assert!(matches!(err, CoreError::InvalidPrefix(_)));

        // Length bounds: 1 and 6 rejected.
        for bad_len in [1u8, 6u8] {
            let err = build_plan(
                &files,
                &BTreeMap::new(),
                &RenameMode::Randomize {
                    prefix: String::new(),
                    strategy: RandomizeStrategy::Alphanumeric { length: bad_len },
                    seed: Some(1),
                },
                &PlannerSettings::default(),
            )
            .unwrap_err();
            assert!(matches!(err, CoreError::InvalidStrategyParam(_)));
        }

        // Uppercase Alphabetical with empty prefix (no underscore, no dot for extensionless).
        let extless = vec![make_file(r"C:\d", "README")];
        let plan = build_plan(
            &extless,
            &BTreeMap::new(),
            &RenameMode::Randomize {
                prefix: String::new(),
                strategy: RandomizeStrategy::Alphabetical { length: 4 },
                seed: Some(7),
            },
            &PlannerSettings {
                random_suffix_case: RandomSuffixCase::Uppercase,
                ..Default::default()
            },
        )
        .unwrap();
        let target = &plan.items[0].target_name;
        assert_eq!(target.len(), 4);
        assert!(target.chars().all(|c| c.is_ascii_uppercase()));

        // Case-insensitive suffix exhaustion: 26^2 = 676 max even under Mixed case!
        let many_files: Vec<ScannedFile> = (0..677)
            .map(|i| make_file(r"C:\d", &format!("f{i}.txt")))
            .collect();
        let exhausted = build_plan(
            &many_files,
            &BTreeMap::new(),
            &RenameMode::Randomize {
                prefix: String::new(),
                strategy: RandomizeStrategy::Alphabetical { length: 2 },
                seed: Some(9),
            },
            &PlannerSettings {
                random_suffix_case: RandomSuffixCase::Mixed,
                ..Default::default()
            },
        )
        .unwrap_err();
        assert!(matches!(exhausted, CoreError::InvalidStrategyParam(_)));

        // Exact capacity (676 files) succeeds with 676 case-insensitively unique stems!
        let exact_files: Vec<ScannedFile> = (0..676)
            .map(|i| make_file(r"C:\d", &format!("f{i}.txt")))
            .collect();
        let exact_plan = build_plan(
            &exact_files,
            &BTreeMap::new(),
            &RenameMode::Randomize {
                prefix: String::new(),
                strategy: RandomizeStrategy::Alphabetical { length: 2 },
                seed: Some(9),
            },
            &PlannerSettings {
                random_suffix_case: RandomSuffixCase::Mixed,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(exact_plan.pending_count, 676);
        let unique_keys: HashSet<String> = exact_plan
            .items
            .iter()
            .map(|i| case_insensitive_key(&i.target_name))
            .collect();
        assert_eq!(unique_keys.len(), 676);
    }

    #[test]
    fn mode2_clean_dots_preserves_compound_ext_and_handles_empty_stem() {
        let files = vec![
            make_file(r"C:\d", "my.cool--file_name.tar.gz"),
            make_file(r"C:\d", "---.txt"),
            make_file(r"C:\d", "already clean.txt"),
        ];

        // With normalize_spaces = true
        let plan_norm = build_plan(
            &files,
            &BTreeMap::new(),
            &RenameMode::CleanDots {
                normalize_spaces: true,
            },
            &PlannerSettings::default(),
        )
        .unwrap();
        assert_eq!(plan_norm.items[0].target_name, "my cool file name.tar.gz");
        assert_eq!(plan_norm.items[0].status, PlanStatus::Pending);
        assert_eq!(
            plan_norm.items[1].status,
            PlanStatus::Invalid(ValidationError::EmptyOrWhitespace)
        );
        assert_eq!(
            plan_norm.items[2].status,
            PlanStatus::Skipped(SkipReason::NoOp)
        );

        // With normalize_spaces = false
        let plan_raw = build_plan(
            &[make_file(r"C:\d", "a--b_c.JPG")],
            &BTreeMap::new(),
            &RenameMode::CleanDots {
                normalize_spaces: false,
            },
            &PlannerSettings::default(),
        )
        .unwrap();
        assert_eq!(plan_raw.items[0].target_name, "a  b c.JPG");
    }

    #[test]
    fn mode3_all_five_styles_and_vietnamese_unicode() {
        let cases = [
            (
                CaseStyle::SentenceCase,
                "đỒNG HỒ. ĐIỆN TỬ VIỆT NAM.JPG",
                "Đồng hồ. Điện tử việt nam.JPG",
            ),
            (
                CaseStyle::LowerCase,
                "ĐỒNG HỒ VIỆT NAM.PNG",
                "đồng hồ việt nam.PNG",
            ),
            (
                CaseStyle::UpperCase,
                "đồng hồ việt nam.png",
                "ĐỒNG HỒ VIỆT NAM.png",
            ),
            (
                CaseStyle::CapitalizedCase,
                "lập trình viên việt nam don't stop.md",
                "Lập Trình Viên Việt Nam Don't Stop.md",
            ),
            (
                CaseStyle::TitleCase,
                "the art of war: a state-of-the-art guide to don't panic in.pdf",
                "The Art of War: A State-of-the-Art Guide to Don't Panic In.pdf",
            ),
        ];

        for (style, input, expected) in cases {
            let plan = build_plan(
                &[make_file(r"C:\d", input)],
                &BTreeMap::new(),
                &RenameMode::CaseConvert { style },
                &PlannerSettings::default(),
            )
            .unwrap();
            assert_eq!(
                plan.items[0].target_name, expected,
                "style {style:?} failed for '{input}'"
            );
        }

        // Decomposed NFD Vietnamese character (e + combining acute + combining circumflex) stays intact.
        let nfd_input = "e\u{0302}\u{0301}ch xanh.txt";
        let plan_nfd = build_plan(
            &[make_file(r"C:\d", nfd_input)],
            &BTreeMap::new(),
            &RenameMode::CaseConvert {
                style: CaseStyle::SentenceCase,
            },
            &PlannerSettings::default(),
        )
        .unwrap();
        assert_eq!(
            plan_nfd.items[0].target_name,
            "E\u{0302}\u{0301}ch xanh.txt"
        );
    }

    #[test]
    fn case_only_rename_and_in_batch_swap_are_allowed() {
        // Case-only rename: NOT NoOp and NOT self-collision.
        let case_only = vec![make_file(r"C:\d", "photo.jpg")];
        let sibs = siblings_map(&[(r"C:\d", &["photo.jpg"])]);
        let plan = build_plan(
            &case_only,
            &sibs,
            &RenameMode::CaseConvert {
                style: CaseStyle::UpperCase,
            },
            &PlannerSettings {
                collision_handling: CollisionHandling::Skip,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(plan.items[0].target_name, "PHOTO.jpg");
        assert_eq!(plan.items[0].status, PlanStatus::Pending);

        // In-batch swap: a.txt -> b.txt and b.txt -> a.txt via deterministic NumericOnly or direct test.
        // We simulate a swap by renaming "a_b.txt" <-> "a b.txt" is not a swap; instead test
        // two files in a swap using a direct folder collision helper call.
        let swap_files = vec![make_file(r"C:\d", "a.txt"), make_file(r"C:\d", "b.txt")];
        let swap_sibs = siblings_map(&[(r"C:\d", &["a.txt", "b.txt"])]);
        let mut targets = vec!["b.txt".to_string(), "a.txt".to_string()];
        let mut statuses = vec![PlanStatus::Pending, PlanStatus::Pending];
        let mut resolved = vec![false, false];
        resolve_folder_collisions(
            &PathBuf::from(r"C:\d"),
            &[0, 1],
            &swap_files,
            &swap_sibs,
            CollisionHandling::Skip,
            &mut targets,
            &mut statuses,
            &mut resolved,
        );
        assert_eq!(statuses, vec![PlanStatus::Pending, PlanStatus::Pending]);
    }

    #[test]
    fn collision_skip_tie_breaks_deterministically_and_runs_fixpoint() {
        // Two batch items target the same unoccupied name "foo bar.txt":
        // first stays Pending, second becomes Skipped(Collision).
        let files = vec![
            make_file(r"C:\d", "foo.bar.txt"),
            make_file(r"C:\d", "foo_bar.txt"),
        ];
        let sibs = siblings_map(&[(r"C:\d", &["foo.bar.txt", "foo_bar.txt"])]);
        let plan_skip = build_plan(
            &files,
            &sibs,
            &RenameMode::CleanDots {
                normalize_spaces: true,
            },
            &PlannerSettings {
                collision_handling: CollisionHandling::Skip,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(plan_skip.items[0].status, PlanStatus::Pending);
        assert_eq!(plan_skip.items[0].target_name, "foo bar.txt");
        assert_eq!(
            plan_skip.items[1].status,
            PlanStatus::Skipped(SkipReason::Collision)
        );

        // Fixpoint test:
        // Item 0: a.txt -> b.txt
        // Item 1: b.txt -> existing.txt (blocked by untouched sibling "EXISTING.TXT" -> Skipped!)
        // Because Item 1 is Skipped, "b.txt" stays occupied on disk, so Item 0 MUST also be Skipped!
        let chain_files = vec![make_file(r"C:\d", "a.txt"), make_file(r"C:\d", "b.txt")];
        let chain_sibs = siblings_map(&[(r"C:\d", &["a.txt", "b.txt", "EXISTING.TXT"])]);
        let mut targets = vec!["b.txt".to_string(), "existing.txt".to_string()];
        let mut statuses = vec![PlanStatus::Pending, PlanStatus::Pending];
        let mut resolved = vec![false, false];
        resolve_folder_collisions(
            &PathBuf::from(r"C:\d"),
            &[0, 1],
            &chain_files,
            &chain_sibs,
            CollisionHandling::Skip,
            &mut targets,
            &mut statuses,
            &mut resolved,
        );
        assert_eq!(
            statuses,
            vec![
                PlanStatus::Skipped(SkipReason::Collision),
                PlanStatus::Skipped(SkipReason::Collision),
            ]
        );
    }

    #[test]
    fn collision_auto_suffix_avoids_untouched_siblings_and_non_moving_items() {
        // Untouched sibling "foo bar.tar.gz" (case-insensitive) and "foo bar (1).tar.gz" exist.
        // Batch has "foo.bar.tar.gz" and "foo_bar.tar.gz".
        // Expected: "foo bar (2).tar.gz" and "foo bar (3).tar.gz".
        let files = vec![
            make_file(r"C:\d", "foo.bar.tar.gz"),
            make_file(r"C:\d", "foo_bar.tar.gz"),
        ];
        let sibs = siblings_map(&[(
            r"C:\d",
            &[
                "foo.bar.tar.gz",
                "foo_bar.tar.gz",
                "FOO BAR.TAR.GZ",
                "foo bar (1).tar.gz",
            ],
        )]);

        let plan = build_plan(
            &files,
            &sibs,
            &RenameMode::CleanDots {
                normalize_spaces: true,
            },
            &PlannerSettings {
                collision_handling: CollisionHandling::AutoSuffix,
                ..Default::default()
            },
        )
        .unwrap();

        assert_eq!(plan.pending_count, 2);
        assert_eq!(plan.items[0].target_name, "foo bar (2).tar.gz");
        assert!(plan.items[0].collision_resolved);
        assert_eq!(plan.items[1].target_name, "foo bar (3).tar.gz");
        assert!(plan.items[1].collision_resolved);
    }

    #[test]
    fn non_moving_noop_item_blocks_target_name() {
        // Item 0: "hello world.txt" -> NoOp (stays at "hello world.txt")
        // Item 1: "hello.world.txt" -> wants "hello world.txt" -> collides with Item 0!
        let files = vec![
            make_file(r"C:\d", "hello world.txt"),
            make_file(r"C:\d", "hello.world.txt"),
        ];
        let sibs = siblings_map(&[(r"C:\d", &["hello world.txt", "hello.world.txt"])]);

        let plan_skip = build_plan(
            &files,
            &sibs,
            &RenameMode::CleanDots {
                normalize_spaces: true,
            },
            &PlannerSettings {
                collision_handling: CollisionHandling::Skip,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            plan_skip.items[0].status,
            PlanStatus::Skipped(SkipReason::NoOp)
        );
        assert_eq!(
            plan_skip.items[1].status,
            PlanStatus::Skipped(SkipReason::Collision)
        );

        let plan_auto = build_plan(
            &files,
            &sibs,
            &RenameMode::CleanDots {
                normalize_spaces: true,
            },
            &PlannerSettings {
                collision_handling: CollisionHandling::AutoSuffix,
                ..Default::default()
            },
        )
        .unwrap();
        assert_eq!(
            plan_auto.items[0].status,
            PlanStatus::Skipped(SkipReason::NoOp)
        );
        assert_eq!(plan_auto.items[1].status, PlanStatus::Pending);
        assert_eq!(plan_auto.items[1].target_name, "hello world (1).txt");
        assert!(plan_auto.items[1].collision_resolved);
    }

    #[test]
    fn reserved_device_name_target_is_marked_invalid() {
        // Mode 2 turns "c.o.n" -> "c o n" (valid), whereas Mode 3 turns "con.txt" -> "CON.txt" (reserved!).
        let files = vec![make_file(r"C:\d", "con.txt")];
        let plan = build_plan(
            &files,
            &BTreeMap::new(),
            &RenameMode::CaseConvert {
                style: CaseStyle::UpperCase,
            },
            &PlannerSettings::default(),
        )
        .unwrap();
        assert!(matches!(
            plan.items[0].status,
            PlanStatus::Invalid(ValidationError::ReservedDeviceName(_))
        ));
        assert_eq!(plan.invalid_count, 1);
    }
}
