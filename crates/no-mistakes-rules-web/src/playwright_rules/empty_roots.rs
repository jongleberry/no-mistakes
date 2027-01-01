//! Says that a uniqueness rule has nothing to check in a selector root.
use super::{selection::RuleSelection, PLAYWRIGHT_UNIQUE_HTML_IDS, PLAYWRIGHT_UNIQUE_TEST_IDS};
use no_mistakes_core::codebase::rules::configured_root::config_file_for_finding;
use no_mistakes_core::codebase::rules::RuleFinding;
use no_mistakes_core::config::v2::NoMistakesConfig;
use no_mistakes_core::playwright::config::Settings;
use no_mistakes_core::playwright::fsutil::{walk_files_from_snapshot, VisiblePathSnapshot};
use no_mistakes_core::playwright::selectors::is_source_file;
use std::path::Path;

/// The default root is `app`, so a repository with its components elsewhere
/// would pass without a word. These are advisories under every policy.
pub(super) fn advisories(
    root: &Path,
    config: &NoMistakesConfig,
    selection: &RuleSelection,
    settings: &Settings,
    snapshot: &VisiblePathSnapshot,
) -> Vec<RuleFinding> {
    let rules = [
        (selection.unique_test_ids, PLAYWRIGHT_UNIQUE_TEST_IDS),
        (selection.unique_html_ids, PLAYWRIGHT_UNIQUE_HTML_IDS),
    ]
    .into_iter()
    .filter_map(|(selected, rule)| selected.then_some(rule))
    .collect::<Vec<_>>();
    if rules.is_empty() {
        return Vec::new();
    }
    let file = config_file_for_finding(root, config);
    settings
        .selector_roots
        .iter()
        .filter(|folder| {
            let folder = no_mistakes_invocation::RepoPath::resolve_os_path(root, folder);
            !walk_files_from_snapshot(&folder, snapshot)
                .iter()
                .any(|path| is_source_file(path))
        })
        .flat_map(|folder| rules.iter().map(move |rule| (folder, *rule)))
        .map(|(folder, rule)| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: rule.to_string(),
            file: file.clone(),
            line: 1,
            message: format!(
                "selector root `{folder}` holds no source file, so {rule} checks nothing there; set `tests.playwright.selectorRoots` to the folders that hold your components, or declare a `type: nextjs` project"
            ),
            import: None,
            target: Some(folder.clone()),
        })
        .collect()
}
