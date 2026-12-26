use crate::codebase::ts_source::ADMITTABLE_SKIP_DIRS;

fn admittable_dir_bit(name: &str) -> u8 {
    ADMITTABLE_SKIP_DIRS
        .iter()
        .position(|dir| *dir == name)
        .map_or(0, |index| 1u8 << index)
}

pub(crate) fn path_has_admittable_dir(root: &Path, path: &Path, mask: u8) -> bool {
    let relative = path.strip_prefix(root).unwrap_or(path);
    mask != 0
        && relative.components().any(|component| {
            component
                .as_os_str()
                .to_str()
                .is_some_and(|name| (admittable_dir_bit(name) & mask) != 0)
        })
}

pub(crate) fn specifier_has_admittable_dir(specifier: &str, mask: u8) -> bool {
    mask != 0
        && specifier
            .split(['/', '\\', '?', '#'])
            .any(|segment| (admittable_dir_bit(segment) & mask) != 0)
}

fn wildcard_is_segment_bounded(text: &str) -> bool {
    text.match_indices('*').all(|(index, _)| {
        let before = text[..index].chars().next_back();
        let after = text[index + 1..].chars().next();
        matches!(before, None | Some('/' | '\\')) && matches!(after, None | Some('/' | '\\'))
    })
}

/// Return true if any `paths` entry in `tsconfig` can map a specifier to a
/// directory present in `dir_mask`. Partial-segment wildcards (such as `@p*` or
/// `src/d*`) conservatively return true.
pub(crate) fn tsconfig_paths_may_target_skipped(
    root: &Path,
    dir_mask: u8,
    tsconfig: &TsConfig,
) -> bool {
    if dir_mask == 0 || tsconfig.paths.is_empty() {
        return false;
    }
    let base = tsconfig.base_url.as_deref().unwrap_or(&tsconfig.paths_dir);
    tsconfig.paths.iter().any(|(pattern, targets)| {
        if !wildcard_is_segment_bounded(pattern) {
            return true;
        }
        targets.iter().any(|target| {
            if !wildcard_is_segment_bounded(target) {
                return true;
            }
            let (prefix, suffix) = match target.split_once('*') {
                Some((prefix, suffix)) => (prefix, Some(suffix)),
                None => (target.as_str(), None),
            };
            let resolved = crate::codebase::ts_resolver::normalize_path(&base.join(prefix));
            path_has_admittable_dir(root, &resolved, dir_mask)
                || suffix.is_some_and(|suffix| specifier_has_admittable_dir(suffix, dir_mask))
        })
    })
}
