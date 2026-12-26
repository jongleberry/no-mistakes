use crate::tests::{TestPlan, Warning};
use no_mistakes::codebase::dependencies::graph::DepGraph;
use no_mistakes::codebase::ts_resolver::TsConfigDiagnosticKind;
use std::path::Path;

/// A changed file that an unreadable launch folder could start has no read
/// process link. The plan follows the guessed one and says where it comes from.
pub(super) fn extend(root: &Path, graph: &DepGraph, plan: &mut TestPlan) {
    let kind = TsConfigDiagnosticKind::UnreadableLaunchFolder;
    let changed = &plan.changed_files;
    let gaps = graph.launch_gaps().iter();
    let warnings = gaps
        .filter(|gap| changed.iter().any(|file| gap.could_name(Path::new(file))))
        .map(|gap| Warning {
            r#type: crate::tests::unresolved_config::warning_type(kind).into(),
            message: format!(
                "{}. A link to each file it could name is guessed for this test plan",
                gap.detail()
            ),
            file: no_mistakes::codebase::ts_source::relative_slash_path(root, &gap.spawner),
            line: Some(gap.line),
        })
        .collect::<Vec<_>>();
    plan.warnings.extend(warnings);
}

/// A changed file that an undecided Rust name may reach is planned as reached.
pub(super) fn names(root: &Path, graph: &DepGraph, plan: &mut TestPlan) {
    let kind = TsConfigDiagnosticKind::UnplacedRustName;
    let changed = &plan.changed_files;
    let gaps = graph.name_gaps().iter();
    let warnings = gaps
        .filter_map(|gap| {
            let target = no_mistakes::codebase::ts_source::relative_slash_path(root, &gap.target);
            if !changed.contains(&target) {
                return None;
            }
            // The message names the file as `file` does, not by this machine's path.
            let mut shown = gap.clone();
            shown.target = target.into();
            Some(Warning {
                r#type: crate::tests::unresolved_config::warning_type(kind).into(),
                message: format!("{}. This test plan follows the link", shown.detail()),
                file: no_mistakes::codebase::ts_source::relative_slash_path(root, &gap.source),
                line: None,
            })
        })
        .collect::<Vec<_>>();
    plan.warnings.extend(warnings);
}

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "launch_warnings_tests.rs"]
mod launch_warnings_tests;
