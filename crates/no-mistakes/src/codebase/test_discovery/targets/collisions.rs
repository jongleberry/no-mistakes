use super::TestRunner;
use crate::codebase::testing_analysis::discovered_tests::{
    DiscoveredTests, DiscoveryProjectWarning,
};
use crate::codebase::ts_source::relative_slash_path;
use std::collections::BTreeMap;
use std::path::Path;

// Keep ordinary commands stable. Index the filters once so that finding a
// shorter filter inside another test path does not require pairwise scans.
pub(in crate::codebase::test_discovery) fn narrow_filters(
    root: &Path,
    runner: TestRunner,
    discovered: &mut DiscoveredTests,
) -> anyhow::Result<()> {
    if discovered.tests.len() < 2
        || !matches!(
            runner,
            TestRunner::Jest | TestRunner::Bun | TestRunner::Playwright | TestRunner::Vitest
        )
    {
        return Ok(());
    }
    let files: Vec<_> = discovered
        .tests
        .iter()
        .map(|path| relative_slash_path(root, path))
        .collect();
    // An operand can only select siblings reachable with the same runner flags.
    // Keep the target index since a file can belong to multiple projects.
    let mut scopes = BTreeMap::new();
    for (index, path) in discovered.tests.iter().enumerate() {
        for (slot, target) in discovered.targets_by_path[path].iter().enumerate() {
            let scope = (
                target.config.as_deref(),
                target.workspace,
                target.project.as_deref(),
            );
            scopes
                .entry(scope)
                .or_insert_with(Vec::new)
                .push((index, slot));
        }
    }
    let mut collisions = BTreeMap::new();
    for members in scopes.into_values().filter(|members| members.len() > 1) {
        let filters = aho_corasick::AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(members.iter().map(|&(index, _)| &files[index]))?;
        for &(index, _) in &members {
            for hit in filters.find_overlapping_iter(&files[index]) {
                let selected = members[hit.pattern().as_usize()];
                if selected.0 != index {
                    collisions.entry(selected).or_insert(&files[index]);
                }
            }
        }
    }
    for ((index, slot), other) in collisions {
        let path = &discovered.tests[index];
        let file = &files[index];
        if runner == TestRunner::Vitest {
            discovered.command_warnings.insert(path.clone(), DiscoveryProjectWarning {
                r#type: "vitest-substring-filter".into(),
                file: file.clone(),
                message: format!("Vitest matches file paths by substring. The filter for `{file}` may also run `{other}`."),
            });
            continue;
        }
        let targets = discovered
            .targets_by_path
            .get_mut(path)
            .expect("indexed test");
        let args = &mut targets[slot].runner_args;
        let end = super::selector_boundary(runner.as_str(), args);
        let (selector, flags) = args[..end]
            .split_last_mut()
            .expect("JS targets have a file selector");
        match runner {
            TestRunner::Jest if !flags.iter().any(|arg| arg == "--runTestsByPath") => {
                let index = flags.len();
                args.insert(index, "--runTestsByPath".into());
            }
            TestRunner::Bun => selector.insert_str(0, "./"),
            TestRunner::Playwright => *selector = format!("/{selector}$"),
            _ => {}
        }
    }
    Ok(())
}
