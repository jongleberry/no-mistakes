use crate::integration_tests::test_config::jest::mapper::slash_path;
use crate::integration_tests::types::ModuleNameMapping;
use no_mistakes_testing_engine::vitest_project_merge::RuntimeAliases;
use std::path::Path;

/// Bind literal file aliases to the existing project-scoped import traversal.
/// Vite matches a whole path segment, with the first match winning.
pub(super) fn for_project(aliases: &RuntimeAliases, root: &Path) -> Vec<ModuleNameMapping> {
    let RuntimeAliases::Vite(entries) = aliases else {
        return Vec::new();
    };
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
                    ))
                    .replace('$', "$$");
                    format!("{path}$1")
                })
                .into_iter()
                .collect();
            ModuleNameMapping {
                pattern: format!("^{}(/.*)?$", regex::escape(key)),
                replacements,
                require_from: None,
            }
        })
        .collect()
}
