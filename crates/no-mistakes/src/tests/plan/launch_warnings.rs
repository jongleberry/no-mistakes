use crate::tests::{TestPlan, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;
use std::path::Path;

/// A changed file that an unreadable launch folder could start has no process
/// edge to the tests behind it. The plan says so and selects as before.
pub(super) fn extend(root: &Path, graph: &DepGraph, plan: &mut TestPlan) {
    let kind = TsConfigDiagnosticKind::UnreadableLaunchFolder;
    let changed = &plan.changed_files;
    let gaps = graph.launch_gaps().iter();
    let warnings = gaps
        .filter(|gap| changed.iter().any(|file| gap.could_name(Path::new(file))))
        .map(|gap| Warning {
            r#type: crate::tests::unresolved_config::warning_type(kind).into(),
            message: gap.detail(),
            file: no_mistakes::codebase::ts_source::relative_slash_path(root, &gap.spawner),
            line: Some(gap.line),
        })
        .collect::<Vec<_>>();
    plan.warnings.extend(warnings);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "launch_warnings_tests.rs"]
mod launch_warnings_tests;
