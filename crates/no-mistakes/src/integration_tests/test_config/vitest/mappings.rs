use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::ModuleNameMapping;
use std::path::Path;

/// Bind literal file aliases to the existing project-scoped import traversal.
/// Vite matches a whole path segment, with the first match winning.
pub(super) fn for_entries(entries: &[(String, String)], root: &Path) -> Vec<ModuleNameMapping> {
    entries
        .iter()
        .map(|(key, target)| {
            // A package match stops lookup without creating a local file edge.
            let file = Path::new(target).is_absolute()
                || target.starts_with("./")
                || target.starts_with("../");
            let replacements = file
                .then(|| {
                    let path = slash_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                        root, target,
                    ));
                    if key.ends_with('/') {
                        format!("{}/$1", path.trim_end_matches('/').replace('$', "$$"))
                    } else {
                        format!("{}$1", path.replace('$', "$$"))
                    }
                })
                .into_iter()
                .collect();
            let pattern = if key.ends_with('/') {
                format!("^{}(.*)$", regex::escape(key))
            } else {
                format!("^{}(/.*)?$", regex::escape(key))
            };
            ModuleNameMapping {
                pattern,
                replacements,
                require_from: None,
            }
        })
        .collect()
}
