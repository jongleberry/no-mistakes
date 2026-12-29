use super::TestRunner;
use crate::codebase::testing_analysis::discovered_tests::{
    DiscoveredTests, DiscoveryProjectWarning,
};
use crate::codebase::ts_source::relative_slash_path;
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
    let filters = aho_corasick::AhoCorasick::builder()
        .ascii_case_insensitive(true)
        .build(&files)?;
    let mut collisions = vec![None; files.len()];
    for (index, other) in files.iter().enumerate() {
        for hit in filters.find_overlapping_iter(other) {
            let selected = hit.pattern().as_usize();
            if selected != index {
                collisions[selected].get_or_insert(other);
            }
        }
    }
    for (index, other) in collisions.into_iter().enumerate() {
        let Some(other) = other else { continue };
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
        for target in discovered
            .targets_by_path
            .get_mut(path)
            .into_iter()
            .flatten()
        {
            let Some((selector, flags)) = target.runner_args.split_last_mut() else {
                continue;
            };
            match runner {
                TestRunner::Jest if !flags.iter().any(|arg| arg == "--runTestsByPath") => {
                    let index = flags.len();
                    target.runner_args.insert(index, "--runTestsByPath".into());
                }
                TestRunner::Bun => selector.insert_str(0, "./"),
                TestRunner::Playwright => *selector = format!("/{selector}$"),
                _ => {}
            }
        }
    }
    Ok(())
}
