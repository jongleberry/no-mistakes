//! Per-file `@jest-environment` resolution grouping for Jest setup projects.
use crate::codebase::test_discovery::TestRunner;
use crate::integration_tests::test_config::jest::mapper::BoundMapper;
use crate::integration_tests::types::ConfigProject;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Tests whose docblock changes their export conditions resolve with their own
/// resolvers, grouped so one condition list shares one resolver.
pub(super) fn projection(
    workspace: Option<&crate::codebase::workspace_resolution::IndexedWorkspaceMap>,
    project: &ConfigProject,
    facts: Option<&dyn crate::codebase::dependencies::graph::TsFactLookup>,
    candidates: &[PathBuf],
    graph_facts: &crate::codebase::ts_source::facts::TsFactMap,
    owns: impl Fn(&Path) -> bool,
) -> Option<crate::codebase::dependencies::graph::JestDocblockProjection> {
    use crate::integration_tests::test_config::jest::docblock;
    let workspace = workspace?;
    let default = (
        project.vitest_conditions.names.clone(),
        project.vitest_conditions.unknown,
    );
    let lookup = |path: &Path| {
        facts
            .and_then(|facts| facts.get_ts_facts(path))
            .or_else(|| graph_facts.get(path))
    };
    let mut groups: BTreeMap<(Vec<String>, bool), Vec<PathBuf>> = BTreeMap::new();
    let mut invalid = Vec::new();
    for path in candidates {
        // Check the shared fact map first so glob ownership matching runs only
        // on files that carry a Jest docblock.
        let Some(docblock_facts) = lookup(path).and_then(|facts| facts.jest_docblock.as_ref()) else {
            continue;
        };
        if !owns(path) {
            continue;
        }
        if docblock::docblock_is_invalid(docblock_facts) {
            let line = docblock_facts
                .environment_options
                .as_ref()
                .filter(|(raw, _)| {
                    docblock_facts.environment_options_repeated
                        || docblock::docblock_conditions(raw).is_err()
                })
                .or(docblock_facts.environment.as_ref())
                .or(docblock_facts.environment_options.as_ref())
                .map(|(_, line)| *line)
                .unwrap_or(1);
            invalid.push((path.clone(), line));
        }
        let effective = docblock::effective_conditions(&project.jest_environment, Some(docblock_facts));
        let key = (effective.names.clone(), effective.unknown);
        if key != default {
            groups.entry(key).or_default().push(path.clone());
        }
    }
    let mut resolvers = Vec::new();
    let mut assignments = BTreeMap::new();
    for ((names, unknown), paths) in groups {
        let Some(resolver) = workspace.jest_resolver(&names, unknown) else {
            continue;
        };
        let index = resolvers.len();
        resolvers.push(std::sync::Arc::new(resolver));
        for path in paths {
            assignments.insert(path, index);
        }
    }
    (!resolvers.is_empty() || !invalid.is_empty()).then_some(crate::codebase::dependencies::graph::JestDocblockProjection {
        resolvers,
        assignments,
        invalid,
    })
}

pub(super) fn runner_mapper(
    runner: TestRunner,
    project: &ConfigProject,
    workspace: &crate::codebase::workspace_resolution::IndexedWorkspaceMap,
) -> Option<BoundMapper> {
    let conditions = &project.vitest_conditions;
    let resolver = match runner {
        TestRunner::Vitest => workspace.vitest_resolver(
            &conditions.names,
            conditions.browser.unwrap_or(false),
            conditions.unknown,
        ),
        TestRunner::Jest => workspace.jest_resolver(&conditions.names, conditions.unknown),
        _ => None,
    }?;
    Some(BoundMapper::Vitest(std::sync::Arc::new(resolver)))
}
