/// Folders that hold installed or generated tool state, never imported source.
pub(crate) const NEVER_ADMITTED_DIRS: &[&str] = &["node_modules", ".git", ".next"];

/// Built-in skipped folder names whose imported source files may join the
/// graph. Bit positions match `candidate_dir_mask`.
pub(crate) const ADMITTABLE_SKIP_DIRS: &[&str] =
    &["build", "coverage", "dist", "fixtures", "target"];

/// Subset of [`ADMITTABLE_SKIP_DIRS`] holding build output. Imports into these
/// folders are followed only when `filesystem.followBuildOutput` is `true`.
pub(crate) const BUILD_OUTPUT_SKIP_DIRS: &[&str] = &["build", "coverage", "dist", "target"];

pub(crate) const FIXTURES_DIR_BIT: u8 = 1u8 << 3;
pub(crate) const BUILD_OUTPUT_DIR_MASK: u8 = (1u8 << 0) | (1u8 << 1) | (1u8 << 2) | (1u8 << 4);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(crate) struct SkippedCandidateMasks {
    pub(crate) admittable: u8,
    pub(crate) withheld_build_output: u8,
    pub(crate) fixtures_outside_build_output: bool,
}

fn admittable_dir_bit(name: &str) -> u8 {
    ADMITTABLE_SKIP_DIRS
        .iter()
        .position(|dir| *dir == name)
        .map_or(0, |index| 1u8 << index)
}

/// Compute bitmasks of admittable and withheld built-in skipped folders
/// present in `visible_paths` (excluding `NEVER_ADMITTED_DIRS` and
/// `skip_directories`) without allocating a candidate `Vec<PathBuf>`.
pub(crate) fn skipped_import_candidate_dir_masks(
    root: &Path,
    skip_directories: &[String],
    follow_build_output: bool,
    visible_paths: &[PathBuf],
) -> SkippedCandidateMasks {
    const ALL_BITS: u8 = (1u8 << ADMITTABLE_SKIP_DIRS.len()) - 1;
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    let mut masks = SkippedCandidateMasks::default();
    for path in visible_paths {
        if crate::invocation::check_timeout().is_err() {
            break;
        }
        if !path
            .extension()
            .and_then(|extension| extension.to_str())
            .is_some_and(|extension| TS_JS_EXTENSIONS.contains(&extension))
        {
            continue;
        }
        let owned;
        let (candidate, relative) = match path.strip_prefix(&root) {
            Ok(relative) => (path.as_path(), relative),
            Err(_) => {
                owned = normalized_visible_path(path);
                let Ok(relative) = owned.strip_prefix(&root) else {
                    continue;
                };
                (owned.as_path(), relative)
            }
        };
        let mut dir_bits = 0u8;
        let mut never = false;
        for component in relative.components() {
            if let Some(name) = component.as_os_str().to_str() {
                if NEVER_ADMITTED_DIRS.contains(&name) {
                    never = true;
                    break;
                }
                dir_bits |= admittable_dir_bit(name);
            }
        }
        if never || dir_bits == 0 {
            continue;
        }
        let build_bits = dir_bits & BUILD_OUTPUT_DIR_MASK;
        let is_outside_fixture = build_bits == 0 && (dir_bits & FIXTURES_DIR_BIT) != 0;
        let needs_fixture_flag = is_outside_fixture && !masks.fixtures_outside_build_output;
        let new_bits = if follow_build_output {
            dir_bits & !masks.admittable
        } else if build_bits != 0 {
            build_bits & !masks.withheld_build_output
        } else {
            FIXTURES_DIR_BIT & !masks.admittable
        };
        if new_bits == 0 && !needs_fixture_flag {
            continue;
        }
        if skip_directories.is_empty() || !matcher.matches(&root, candidate, false) {
            if is_outside_fixture {
                masks.fixtures_outside_build_output = true;
            }
            if follow_build_output || build_bits == 0 {
                masks.admittable |= new_bits;
            } else {
                masks.withheld_build_output |= new_bits;
            }
            let covered = if follow_build_output {
                masks.admittable
            } else {
                masks.admittable | masks.withheld_build_output
            };
            if covered == ALL_BITS && masks.fixtures_outside_build_output {
                break;
            }
        }
    }
    masks
}

/// The visible TS/JS files withheld by `mask` (build-output folders while
/// `filesystem.followBuildOutput` is `false`), excluding `NEVER_ADMITTED_DIRS`
/// and `skip_directories`, with no file reads.
pub(crate) fn discover_withheld_build_output_files(
    root: &Path,
    skip_directories: &[String],
    mask: u8,
    visible_paths: &[PathBuf],
) -> crate::fx::PathSet {
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    visible_paths
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| TS_JS_EXTENSIONS.contains(&extension))
        })
        .map(|path| normalized_visible_path(path))
        .filter(|path| {
            path.strip_prefix(&root).is_ok_and(|relative| {
                let mut dir_bits = 0u8;
                for component in relative.components() {
                    if let Some(name) = component.as_os_str().to_str() {
                        if NEVER_ADMITTED_DIRS.contains(&name) {
                            return false;
                        }
                        dir_bits |= admittable_dir_bit(name);
                    }
                }
                (dir_bits & mask) != 0
                    && (skip_directories.is_empty() || !matcher.matches(&root, path, false))
            })
        })
        .collect()
}

/// The visible source files that discovery leaves out only because of a
/// built-in skipped folder. An import with no other target may admit one.
/// `skip_directories` entries are never candidates. When
/// `follow_build_output` is `false`, build-output folders are excluded.
pub(crate) fn discover_skipped_import_candidates(
    root: &Path,
    skip_directories: &[String],
    follow_build_output: bool,
    visible_paths: &[PathBuf],
) -> Vec<PathBuf> {
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    visible_paths
        .iter()
        .take_while(|_| crate::invocation::check_timeout().is_ok())
        // Check extension before normalizing so non-TS/JS files allocate nothing.
        .filter(|path| {
            path.extension()
                .and_then(|extension| extension.to_str())
                .is_some_and(|extension| TS_JS_EXTENSIONS.contains(&extension))
        })
        .filter_map(|path| {
            let owned;
            let (candidate, relative) = match path.strip_prefix(&root) {
                Ok(relative) => (path.as_path(), relative),
                Err(_) => {
                    owned = normalized_visible_path(path);
                    let relative = owned.strip_prefix(&root).ok()?;
                    (owned.as_path(), relative)
                }
            };
            let mut has_builtin = false;
            for component in relative.components() {
                if let Some(name) = component.as_os_str().to_str() {
                    if NEVER_ADMITTED_DIRS.contains(&name)
                        || (!follow_build_output && BUILD_OUTPUT_SKIP_DIRS.contains(&name))
                    {
                        return None;
                    }
                    if SKIP_DIRS.contains(&name) {
                        has_builtin = true;
                    }
                }
            }
            if !has_builtin || (!skip_directories.is_empty() && matcher.matches(&root, candidate, false)) {
                return None;
            }
            Some(normalized_visible_path(candidate))
        })
        .collect()
}
