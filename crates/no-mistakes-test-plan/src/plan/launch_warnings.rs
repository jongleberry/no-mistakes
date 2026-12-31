use no_mistakes_core::codebase::dependencies::graph::DepGraph;
use no_mistakes_core::codebase::ts_resolver::TsConfigDiagnosticKind;
use no_mistakes_core::tests::{TestPlan, Warning};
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
            r#type: no_mistakes_core::tests::unresolved_config::warning_type(kind).into(),
            message: format!(
                "{}. A link to each file it could name is guessed for this test plan",
                gap.detail()
            ),
            file: no_mistakes_core::codebase::ts_source::relative_slash_path(root, &gap.spawner),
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
            let target =
                no_mistakes_core::codebase::ts_source::relative_slash_path(root, &gap.target);
            if !changed.contains(&target) {
                return None;
            }
            // The message names the file as `file` does, not by this machine's path.
            let mut shown = gap.clone();
            shown.target = target.into();
            Some(Warning {
                r#type: no_mistakes_core::tests::unresolved_config::warning_type(kind).into(),
                message: format!("{}. This test plan follows the link", shown.detail()),
                file: no_mistakes_core::codebase::ts_source::relative_slash_path(root, &gap.source),
                line: None,
            })
        })
        .collect::<Vec<_>>();
    plan.warnings.extend(warnings);
}

pub(super) fn graph_warnings(
    prepared: &no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest,
    args: &super::PlanArgs,
    plan: &mut TestPlan,
) -> anyhow::Result<()> {
    let (graph, json_assets) = prepared.graph_with_json_assets()?;
    if no_mistakes_core::tests::prepared_plan::javascript_dependency_framework(args.framework) {
        json_assets.narrow_plan(&prepared.root, graph, plan);
        extend(&prepared.root, graph, plan);
        names(&prepared.root, graph, plan);
    }
    if graph.route_omissions().is_empty() && graph.mount_gaps().is_empty() {
        return Ok(());
    }
    let reached_files = |include_fallback: bool| {
        plan.selected_tests
            .iter()
            .flat_map(|test| &test.reasons)
            // A package fallback may select every client without reaching any
            // of them through the change.
            .filter(|reason| {
                include_fallback || !reason.via.iter().any(|via| via.ends_with(" fallback"))
            })
            .flat_map(|reason| &reason.path)
            .map(|node| node.as_str())
            .chain(plan.changed_files.iter().map(String::as_str))
            .map(|file| file.split('#').next().unwrap_or_default())
            .collect::<std::collections::HashSet<_>>()
    };
    let reached = reached_files(false);
    for gap in graph.mount_gaps() {
        if reached.contains(gap.file.as_str())
            || gap
                .affected_files
                .iter()
                .any(|file| reached.contains(file.as_str()))
        {
            plan.warnings.push(Warning {
                r#type: if gap.file.ends_with(".py") || gap.file.ends_with(".pyi") {
                    "fastapi-route-unresolved".into()
                } else {
                    no_mistakes_core::tests::unresolved_config::warning_type(
                        TsConfigDiagnosticKind::OmittedServerRoute,
                    )
                    .into()
                },
                message: gap.message.clone(),
                file: gap.file.clone(),
                line: Some(gap.line as u32),
            });
        }
    }
    if graph.route_omissions().is_empty() {
        return Ok(());
    }
    let reached = reached_files(true);
    for gap in graph.route_omissions() {
        if gap.affected_files.is_empty()
            || reached.contains(gap.file.as_str())
            || gap
                .affected_files
                .iter()
                .any(|file| reached.contains(file.as_str()))
        {
            plan.warnings.push(Warning {
                r#type: no_mistakes_core::tests::unresolved_config::warning_type(
                    TsConfigDiagnosticKind::OmittedServerRoute,
                )
                .into(),
                message: if gap.affected_files.is_empty() {
                    gap.message.clone()
                } else {
                    format!(
                        "The test plan includes possible client links. {}",
                        gap.message
                    )
                },
                file: gap.file.clone(),
                line: Some(gap.line as u32),
            });
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "launch_warnings_tests.rs"]
mod launch_warnings_tests;
