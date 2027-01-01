use super::options::{AliasEntry, AliasFind};
use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::ModuleNameMapping;
use std::path::Path;

/// Bind literal and regex file aliases to the existing project-scoped import traversal.
/// Vite matches a whole path segment for string keys, with the first match winning.
pub(super) fn for_entries(entries: &[AliasEntry], root: &Path) -> Vec<ModuleNameMapping> {
    entries
        .iter()
        .map(|entry| {
            let target = entry.target.as_str();
            // A package match stops lookup without creating a local file edge.
            let file = Path::new(target).is_absolute()
                || target.starts_with("./")
                || target.starts_with("../");
            let raw_path = file.then(|| {
                slash_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                    root, target,
                ))
            });
            match &entry.find {
                AliasFind::Prefix(key) => ModuleNameMapping {
                    pattern: format!("^{}(/.*)?$", regex::escape(key)),
                    replacements: raw_path
                        .map(|path| format!("{}$1", path.replace('$', "$$")))
                        .into_iter()
                        .collect(),
                    require_from: None,
                },
                AliasFind::Regex(pattern) => {
                    if !pattern.ends_with('$') && !pattern.contains('(') {
                        ModuleNameMapping {
                            pattern: format!("{pattern}(.*)$"),
                            replacements: raw_path
                                .map(|path| format!("{}$1", path.replace('$', "$$")))
                                .into_iter()
                                .collect(),
                            require_from: None,
                        }
                    } else {
                        ModuleNameMapping {
                            pattern: pattern.clone(),
                            replacements: raw_path.into_iter().collect(),
                            require_from: None,
                        }
                    }
                }
            }
        })
        .collect()
}
