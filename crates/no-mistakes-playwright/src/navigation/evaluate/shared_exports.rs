//! Routes named `export *` lookups only to targets that can supply the name or
//! have observable side effects.

use super::shared::SharedModules;
use super::{FileNavigation, NavigationModules};
use no_mistakes_ts_facts::fx::{fx_map, fx_set, FxHashMap, FxHashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;

pub(super) struct StarExportIndex {
    /// For each export name, positions in `facts.star_exports` that can provide it.
    named: FxHashMap<Arc<str>, Vec<usize>>,
    /// Positions in `facts.star_exports` that must always be visited (CommonJS,
    /// unparsed targets, spec-reaching targets, or non-inert modules).
    always: Vec<bool>,
}

impl StarExportIndex {
    pub(super) fn build(
        shared: &SharedModules<'_>,
        path: &Path,
        facts: &FileNavigation,
    ) -> Option<Self> {
        let mut named: FxHashMap<Arc<str>, Vec<usize>> = fx_map();
        let mut always = vec![false; facts.star_exports.len()];
        for (position, specifier) in facts.star_exports.iter().enumerate() {
            let spec_text = facts.text(*specifier);
            if matches!(spec_text, "@playwright/test" | "playwright/test") {
                always[position] = true;
                continue;
            }
            let Some(target) = shared.resolve(spec_text, path) else {
                always[position] = true;
                continue;
            };
            let summary = shared.summary(&target);
            if summary.reaches_spec || !summary.is_inert {
                always[position] = true;
            }
            let mut visited = fx_set();
            visited.insert(path.to_path_buf());
            let mut exports = fx_set();
            if !collect_target_exports(shared, &target, &mut visited, &mut exports) {
                always[position] = true;
            }
            for name in exports {
                named.entry(name).or_default().push(position);
            }
        }
        Some(Self { named, always })
    }

    pub(super) fn should_visit(&self, position: usize, name: &str) -> bool {
        if self.always[position] {
            return true;
        }
        self.named
            .get(name)
            .is_some_and(|positions| positions.binary_search(&position).is_ok())
    }
}

/// Returns `false` when a target requires conservative traversal (unparsed or
/// `module.exports = ...` / `export = ...`).
fn collect_target_exports(
    shared: &SharedModules<'_>,
    path: &Path,
    visited: &mut FxHashSet<PathBuf>,
    exports: &mut FxHashSet<Arc<str>>,
) -> bool {
    if !visited.insert(path.to_path_buf()) {
        return true;
    }
    if let Some(static_exports) = shared.static_exports(path) {
        for name in &static_exports.names {
            exports.insert(Arc::from(name.as_str()));
        }
        let mut exact = true;
        for specifier in &static_exports.star_exports {
            if matches!(specifier.as_str(), "@playwright/test" | "playwright/test") {
                exact = false;
                continue;
            }
            match shared.resolve(specifier, path) {
                Some(next) => exact &= collect_target_exports(shared, &next, visited, exports),
                None => exact = false,
            }
        }
        return exact;
    }
    let Some(facts) = shared.facts(path) else {
        return false;
    };
    if facts.commonjs.is_some() {
        return false;
    }
    for &(export, _) in &facts.exports {
        exports.insert(Arc::from(facts.text(export)));
    }
    let mut exact = true;
    for specifier in &facts.star_exports {
        let spec_text = facts.text(*specifier);
        if matches!(spec_text, "@playwright/test" | "playwright/test") {
            exact = false;
            continue;
        }
        match shared.resolve(spec_text, path) {
            Some(next) => exact &= collect_target_exports(shared, &next, visited, exports),
            None => exact = false,
        }
    }
    exact
}
