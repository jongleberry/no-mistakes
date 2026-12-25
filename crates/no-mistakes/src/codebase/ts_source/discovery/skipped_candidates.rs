/// Folders that hold installed or generated tool state, never imported source.
pub(crate) const NEVER_ADMITTED_DIRS: &[&str] = &["node_modules", ".git", ".next"];

/// Built-in skipped folder names whose imported source files may join the
/// graph. Bit positions match `candidate_dir_mask`.
pub(crate) const ADMITTABLE_SKIP_DIRS: &[&str] =
    &["build", "coverage", "dist", "fixtures", "target"];

fn admittable_dir_bit(name: &str) -> u8 {
    ADMITTABLE_SKIP_DIRS
        .iter()
        .position(|dir| *dir == name)
        .map_or(0, |index| 1u8 << index)
}

/// Compute the bitmask of built-in admittable skipped folders present in
/// `visible_paths` (excluding `NEVER_ADMITTED_DIRS` and `skip_directories`)
/// without allocating a candidate `Vec<PathBuf>`.
pub(crate) fn skipped_import_candidate_dir_mask(
    root: &Path,
    skip_directories: &[String],
    visible_paths: &[PathBuf],
) -> u8 {
    const ALL_BITS: u8 = (1u8 << ADMITTABLE_SKIP_DIRS.len()) - 1;
    let root = normalize_discovery_path(root);
    let matcher = SkipDirMatcher::from_slice(skip_directories);
    let mut mask = 0u8;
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
        if never || (dir_bits & !mask) == 0 {
            continue;
        }
        if skip_directories.is_empty() || !matcher.matches(&root, candidate, false) {
            mask |= dir_bits;
            if mask == ALL_BITS {
                break;
            }
        }
    }
    mask
}

/// The visible source files that discovery leaves out only because of a
/// built-in skipped folder. An import with no other target may admit one.
/// `skip_directories` entries are never candidates.
pub(crate) fn discover_skipped_import_candidates(
    root: &Path,
    skip_directories: &[String],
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
        .map(|path| normalized_visible_path(path))
        .filter(|path| {
            path.strip_prefix(&root).is_ok_and(|relative| {
                let mut has_builtin = false;
                for component in relative.components() {
                    if let Some(name) = component.as_os_str().to_str() {
                        if NEVER_ADMITTED_DIRS.contains(&name) {
                            return false;
                        }
                        if SKIP_DIRS.contains(&name) {
                            has_builtin = true;
                        }
                    }
                }
                has_builtin && (skip_directories.is_empty() || !matcher.matches(&root, path, false))
            })
        })
        .collect()
}
