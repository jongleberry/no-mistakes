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
        .filter(|(_, target)| {
            Path::new(target).is_absolute() || target.starts_with("./") || target.starts_with("../")
        })
        .map(|(key, target)| {
            let path = slash_path(&no_mistakes_invocation::RepoPath::resolve_os_path(
                root, target,
            ))
            .replace('$', "$$");
            ModuleNameMapping {
                pattern: format!("^{}(/.*)?$", regex::escape(key)),
                replacements: vec![format!("{path}$1")],
            }
        })
        .collect()
}
