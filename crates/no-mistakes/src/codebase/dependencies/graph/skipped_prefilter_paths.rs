use crate::codebase::ts_source::ADMITTABLE_SKIP_DIRS;

/// Per-`TsConfig` summary of whether bare specifiers can resolve into a
/// built-in skipped folder present in `dir_mask` or an emitted output path.
#[derive(Clone, Debug, Default)]
pub(crate) struct SkippedConfigRule {
    pub(crate) base_url_in_skipped: bool,
    /// `baseUrl` when it contains emitted outputs (without being inside `dir_mask`).
    pub(crate) emitted_base_url: Option<PathBuf>,
    /// `paths` patterns from this config whose target may reach `dir_mask` or
    /// an emitted output path.
    pub(crate) skipped_path_patterns: Vec<String>,
}

impl SkippedConfigRule {
    pub(crate) fn is_active(&self) -> bool {
        self.base_url_in_skipped
            || self.emitted_base_url.is_some()
            || !self.skipped_path_patterns.is_empty()
    }

    pub(crate) fn matches_bare_specifier(
        &self,
        specifier: &str,
        emitted: &EmittedPrefilterIndex,
    ) -> bool {
        if self.base_url_in_skipped {
            return true;
        }
        if let Some(base_url) = self.emitted_base_url.as_deref() {
            let clean = specifier
                .split(['?', '#'])
                .next()
                .unwrap_or(specifier)
                .trim_end_matches('/');
            if !clean.is_empty()
                && emitted.matches_joined_path(&crate::codebase::ts_resolver::normalize_path(
                    &base_url.join(clean),
                ))
            {
                return true;
            }
        }
        self.skipped_path_patterns.iter().any(|pattern| {
            no_mistakes_ts_analysis::ts_resolver::matches_path_pattern(pattern, specifier)
        })
    }
}

pub(crate) fn has_ancestor_in(path: &Path, dirs: &crate::fx::PathSet) -> bool {
    path.ancestors().any(|dir| dirs.contains(dir))
}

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

/// Summarize one `TsConfig`'s `baseUrl` and `paths` entries that may map a
/// bare specifier into a directory present in `dir_mask` or into an emitted
/// output path. Partial-segment wildcards (such as `@p*` or `src/d*`)
/// conservatively stay included.
pub(crate) fn skipped_config_rule_with_emitted(
    root: &Path,
    dir_mask: u8,
    emitted: &EmittedPrefilterIndex,
    tsconfig: &TsConfig,
) -> SkippedConfigRule {
    if dir_mask == 0 && emitted.is_empty() {
        return SkippedConfigRule::default();
    }
    let base_url_in_skipped = dir_mask != 0
        && tsconfig
            .base_url
            .as_deref()
            .is_some_and(|dir| path_has_admittable_dir(root, dir, dir_mask));
    if base_url_in_skipped {
        return SkippedConfigRule {
            base_url_in_skipped: true,
            emitted_base_url: None,
            skipped_path_patterns: Vec::new(),
        };
    }
    let emitted_base_url = tsconfig
        .base_url
        .as_deref()
        .filter(|dir| emitted.dir_contains_output(dir))
        .map(Path::to_path_buf);
    if tsconfig.paths.is_empty() {
        return SkippedConfigRule {
            base_url_in_skipped: false,
            emitted_base_url,
            skipped_path_patterns: Vec::new(),
        };
    }
    let base = tsconfig.base_url.as_deref().unwrap_or(&tsconfig.paths_dir);
    let skipped_path_patterns = tsconfig
        .paths
        .iter()
        .filter(|(pattern, targets)| {
            !wildcard_is_segment_bounded(pattern)
                || targets.iter().any(|target| {
                    if !wildcard_is_segment_bounded(target) {
                        return true;
                    }
                    let (prefix, suffix) = match target.split_once('*') {
                        Some((prefix, suffix)) => (prefix, Some(suffix)),
                        None => (target.as_str(), None),
                    };
                    let resolved = crate::codebase::ts_resolver::normalize_path(&base.join(prefix));
                    let hits_emitted = if suffix.is_some() {
                        emitted.dir_contains_output(&resolved)
                    } else {
                        emitted.matches_joined_path(&resolved)
                    };
                    hits_emitted
                        || path_has_admittable_dir(root, &resolved, dir_mask)
                        || suffix.is_some_and(|suffix| specifier_has_admittable_dir(suffix, dir_mask))
                })
        })
        .map(|(pattern, _)| pattern.clone())
        .collect();
    SkippedConfigRule {
        base_url_in_skipped: false,
        emitted_base_url,
        skipped_path_patterns,
    }
}
