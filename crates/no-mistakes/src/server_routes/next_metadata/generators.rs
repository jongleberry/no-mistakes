use crate::codebase::dependencies::graph::TsFactLookup;
use crate::codebase::ts_resolver::{is_declaration_path, relative_target_from_inventory};
use std::path::{Path, PathBuf};

/// Unknown star targets may supply runtime ids. Only publish a fixed address
/// after every reachable runtime star has been accounted for.
pub(crate) fn generator_lookup<'a>(
    facts: &'a dyn TsFactLookup,
    files: &'a [PathBuf],
) -> impl FnMut(&Path, &str) -> bool + 'a {
    let visible = std::cell::LazyCell::new(|| {
        files
            .iter()
            .map(PathBuf::as_path)
            .collect::<crate::fx::FxHashSet<_>>()
    });
    move |file, name| {
        let mut pending = vec![file.to_owned()];
        let mut seen = crate::fx::PathSet::default();
        while let Some(path) = pending.pop() {
            if !seen.insert(path.clone()) {
                continue;
            }
            let Some(module) = facts.get_ts_facts(&path) else {
                return true;
            };
            let exports = &module.next_metadata_exports;
            if module.parse_error.is_some() || exports.has(name) {
                return true;
            }
            for source in &exports.stars {
                let Some(target) = relative_target_from_inventory(&path, source, |candidate| {
                    visible.contains(candidate)
                })
                .filter(|target| !is_declaration_path(target)) else {
                    return true;
                };
                pending.push(target);
            }
        }
        false
    }
}
