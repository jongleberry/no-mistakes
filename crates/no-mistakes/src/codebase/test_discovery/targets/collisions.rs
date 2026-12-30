use super::super::DiscoveryRequest;
use super::TestRunner;
use crate::codebase::testing_analysis::discovered_tests::{
    DiscoveredTests, DiscoveryProjectWarning,
};
use crate::codebase::ts_source::relative_slash_path;
use crate::tests::targets_directory as directory;
use std::collections::BTreeMap;

// Keep ordinary commands stable. Index the filters once so that finding a
// shorter filter inside another test path does not require pairwise scans.
pub(in crate::codebase::test_discovery) fn narrow_filters(
    request: DiscoveryRequest<'_>,
    discovered: &mut DiscoveredTests,
) -> anyhow::Result<()> {
    let DiscoveryRequest {
        root,
        runner,
        config,
        ..
    } = request;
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
                target
                    .project
                    .as_deref()
                    .filter(|_| runner != TestRunner::Bun),
            );
            scopes
                .entry(scope)
                .or_insert_with(Vec::new)
                .push((index, slot));
        }
    }
    let mut collisions = BTreeMap::new();
    for ((config_path, _, _), members) in
        scopes.into_iter().filter(|(_, members)| members.len() > 1)
    {
        // Vitest shortens the operand at render time, but matches it against full paths.
        let directories = &config.tests.vitest.working_directories;
        let cwd = config_path
            .filter(|_| runner == TestRunner::Vitest && !directories.is_empty())
            .and_then(|path| directory::configured_directory(root, path, directories))
            .map(|(_, cwd)| cwd);
        let operands: Vec<_> = members
            .iter()
            .map(|&(index, _)| {
                let file = &files[index];
                cwd.map_or(std::borrow::Cow::Borrowed(file.as_str()), |cwd| {
                    std::borrow::Cow::Owned(directory::relative(cwd, file))
                })
            })
            .collect();
        let filters = aho_corasick::AhoCorasick::builder()
            .ascii_case_insensitive(true)
            .build(operands.iter().map(|path| path.as_bytes()))?;
        for (pattern_index, &(index, _)) in members.iter().enumerate() {
            for hit in filters.find_overlapping_iter(operands[pattern_index].as_bytes()) {
                let selected = members[hit.pattern().as_usize()];
                if selected.0 != index {
                    let other = &files[index];
                    collisions.entry(selected).or_insert(other);
                    // A different, earlier substring hit may disappear after anchoring.
                    if runner == TestRunner::Playwright
                        && hit.end() == other.len()
                        && (hit.start() == 0 || other.as_bytes()[hit.start() - 1] == b'/')
                    {
                        let path = &discovered.tests[selected.0];
                        discovered
                            .command_warnings
                            .entry(path.clone())
                            .or_insert_with(|| playwright_warning(&files[selected.0], other));
                    }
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

fn playwright_warning(file: &str, other: &str) -> DiscoveryProjectWarning {
    DiscoveryProjectWarning {
        r#type: "playwright-suffix-filter".into(),
        file: file.into(),
        message: format!(
            "Playwright matches absolute paths. The filter for `{file}` may also run `{other}`."
        ),
    }
}
