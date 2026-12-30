use anyhow::{Context, Result};
use no_mistakes_core::tests::plan::generate_plan_with_prepared;
use no_mistakes_core::tests::prepared_plan::PreparedTestPlanRequest;
use no_mistakes_core::tests::{ImpactEdgeDetail, TestPlan};
use no_mistakes_core::tests::{PlanArgs, WhyArgs, WhyFormat};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt::Write;
use std::fs;
use std::path::Path;
use std::process::ExitCode;

#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
pub struct WhyStep {
    pub node: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fallback_reason: Option<String>,
    pub via: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<ImpactEdgeDetail>,
}

type WhyStepsByChangedFile = BTreeMap<String, Vec<WhyStep>>;

pub fn run(args: WhyArgs) -> Result<ExitCode> {
    let context = why_context(&args)?;
    let path_steps = why_steps_with_context(&args, &context)?;
    let mut output = String::new();

    if matches!(args.format, WhyFormat::Json) {
        writeln!(output, "{}", serde_json::to_string(&path_steps)?)?;
    } else if path_steps.is_empty() {
        writeln!(
            output,
            "No path found connecting changed files to test target `{}`.",
            context.test_rel
        )?;
    } else {
        for (changed_file, steps) in &path_steps {
            writeln!(
                output,
                "Path from `{}` to `{}`:",
                changed_file, context.test_rel
            )?;
            if let Some(reason) = steps.iter().find_map(|step| step.fallback_reason.as_ref()) {
                writeln!(output, "  {reason}")?;
            }
            let chain: Vec<String> = steps
                .iter()
                .map(|step| {
                    if let Some(ref via) = step.via {
                        format!(
                            "`{}` ➔ [{}]",
                            step.node,
                            display_via(via, step.detail.as_ref())
                        )
                    } else {
                        format!("`{}`", step.node)
                    }
                })
                .collect();
            writeln!(output, "  {}\n", chain.join(" ➔ "))?;
        }
    }

    no_mistakes_core::invocation::commit_timeout()?;
    print!("{output}");
    Ok(ExitCode::SUCCESS)
}

fn display_via(via: &str, detail: Option<&ImpactEdgeDetail>) -> String {
    match detail {
        Some(ImpactEdgeDetail::VitestSetup { field }) => format!("{via} ({field})"),
        Some(ImpactEdgeDetail::JsonAssetKey { keys }) => format!("{via} ({})", keys.join(", ")),
        Some(ImpactEdgeDetail::Resource { .. }) | None => via.to_string(),
    }
}

const _: fn(WhyArgs) -> Result<ExitCode> = run;

pub fn why_steps(args: &WhyArgs) -> Result<WhyStepsByChangedFile> {
    let context = why_context(args)?;
    why_steps_with_context(args, &context)
}

const _: fn(&WhyArgs) -> Result<WhyStepsByChangedFile> = why_steps;

struct WhyContext {
    root: std::path::PathBuf,
    test_rel: String,
}

fn why_context(args: &WhyArgs) -> Result<WhyContext> {
    if let Some(framework) = &args.framework {
        anyhow::ensure!(
            framework == "cargo",
            "tests why supports only --framework cargo"
        );
        anyhow::ensure!(
            args.changed.is_some() && args.plan.is_none() && args.tsconfig.is_none(),
            "--framework cargo requires --changed and conflicts with --plan and --tsconfig"
        );
    }
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = no_mistakes_core::cli::resolve_optional_root(Some(&args.root), &cwd);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let test_rel = relative_path_str(&root, &args.test);
    Ok(WhyContext { root, test_rel })
}

fn why_steps_with_context(args: &WhyArgs, context: &WhyContext) -> Result<WhyStepsByChangedFile> {
    // Read the given plan, or otherwise run live analysis.
    let (plan, changed, prepared) = match args.plan {
        Some(ref plan_path) => (
            read_plan(plan_path)?,
            args.changed
                .as_ref()
                .map(|p| relative_path_str(&context.root, p)),
            None,
        ),
        None => {
            let (plan, prepared) = run_live_analysis(args, &context.root)?;
            (plan, None, Some(prepared))
        }
    };
    plan.require_test_details()?;
    let steps = steps_from_plan(&plan, &context.test_rel, changed.as_deref());
    let steps = with_unread_sources(args, &plan, steps)?;
    let steps = with_dotnet_failures(args, context, &plan, prepared.as_ref(), steps)?;
    if prepared.is_some() && steps.is_empty() {
        no_mistakes_core::tests::entrypoint_diagnostics::check_live_why(&context.root, args)?;
    }
    Ok(steps)
}

fn read_plan(plan_path: &Path) -> Result<TestPlan> {
    let content = fs::read_to_string(plan_path)
        .with_context(|| format!("Failed to read plan from {}", plan_path.display()))?;
    Ok(TestPlan::from_saved_json(&content)?)
}

/// Convert a decoded plan into `tests why` steps. Keeping this pure lets
/// provenance tests use saved fixtures instead of constructing files at run
/// time, and keeps plan-backed output identical to live analysis.
fn steps_from_plan(
    plan: &TestPlan,
    test_rel: &str,
    changed_rel: Option<&str>,
) -> BTreeMap<String, Vec<WhyStep>> {
    let mut result = BTreeMap::new();

    if let Some(selected) = plan.selected_tests.iter().find(|t| t.test_file == test_rel) {
        for reason in &selected.reasons {
            if changed_rel.is_some_and(|changed| reason.changed_file != changed) {
                continue;
            }

            let mut steps = Vec::new();
            for i in 0..reason.path.len() {
                let node = reason.path[i].to_string();
                let via = reason.via.get(i).cloned();
                let detail = reason.via_details.get(i).cloned().flatten();
                let fallback_reason = (via.as_deref() == Some("cargo fallback"))
                    .then(|| plan.fallback_reason.clone())
                    .flatten();
                steps.push(WhyStep {
                    node,
                    via,
                    detail,
                    fallback_reason,
                });
            }
            // One path per change. A package fallback must not displace a trace.
            if reason.via == ["cargo package fallback"] {
                result.entry(reason.changed_file.clone()).or_insert(steps);
            } else {
                result.insert(reason.changed_file.clone(), steps);
            }
        }
        // Preserve the diagnostic even when a dependency took the path slot.
        for reason in &selected.reasons {
            if reason.via == ["cargo package fallback"] {
                if let Some(first) = result
                    .get_mut(&reason.changed_file)
                    .and_then(|s| s.first_mut())
                {
                    first.fallback_reason.clone_from(&plan.fallback_reason);
                }
            }
        }
    }

    result
}

include!("why_live.rs");

#[cfg(test)]
#[path = "why_tests.rs"]
mod tests;
