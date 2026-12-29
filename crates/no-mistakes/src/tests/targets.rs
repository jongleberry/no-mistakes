use super::prepared_plan::{javascript_dependency_framework, test_runner as runner_for};
use crate::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use crate::tests::{TargetsArgs, TargetsFormat, TestFramework};
use anyhow::{bail, Context, Result};
use no_mistakes::codebase::analysis_session::AnalysisSession;
use no_mistakes::codebase::test_discovery::{discover_tests_with_snapshot, TestExecutionTarget};
use serde::Serialize;
use std::process::ExitCode;

#[path = "targets/paths.rs"]
mod paths;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
mod tests;
use paths::{relative_slash, resolve_input_file};

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TestsTargetsReport {
    pub framework: String,
    pub tests: Vec<TestTargetRow>,
    pub warnings: Vec<TargetWarning>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TestTargetRow {
    pub test_file: String,
    pub targets: Vec<TestExecutionTarget>,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct TargetWarning {
    pub r#type: String,
    pub message: String,
    pub file: String,
}

pub fn run(args: TargetsArgs) -> Result<ExitCode> {
    let report = generate_targets(&args)?;
    let format = if args.json {
        TargetsFormat::Json
    } else {
        args.format.unwrap_or(TargetsFormat::Json)
    };
    let has_blocking_warning = report.warnings.iter().any(|warning| !warning.advisory());
    if matches!(format, TargetsFormat::Commands) && has_blocking_warning {
        let warnings = report
            .warnings
            .iter()
            .map(|warning| format!("warning: {}: {}", warning.file, warning.message))
            .collect::<Vec<_>>()
            .join("\n");
        bail!(
            "{warnings}\n`tests targets --format commands` requires all requested files to be owned by a configured test framework.\n"
        );
    }
    let output = render_targets(&report, format)?;
    crate::invocation::commit_timeout()?;
    if matches!(format, TargetsFormat::Commands | TargetsFormat::Paths) {
        for warning in &report.warnings {
            if warning.advisory() {
                eprintln!("warning: {}: {}", warning.file, warning.message);
            }
        }
    }
    print!("{output}");
    Ok(ExitCode::SUCCESS)
}

pub fn generate_targets(args: &TargetsArgs) -> Result<TestsTargetsReport> {
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = no_mistakes::cli::resolve_optional_root(Some(&args.root), &cwd);
    let root = no_mistakes::codebase::ts_resolver::normalize_path(&root);
    let root = root.canonicalize().unwrap_or(root);
    let session = AnalysisSession::new(crate::diagnostics::current());
    // Keep runner metadata and support files readable regardless of filesystem limits.
    let dataset = session.dataset(&root);
    let config = dataset.source_config(args.config.as_deref())?;
    let runner = runner_for(args.framework);
    let snapshot = session.visible_paths(&root);
    let mut discovered = discover_tests_with_snapshot(&root, &config, runner, &snapshot)?;
    let mut tests = Vec::new();
    let convert_warning = |warning: DiscoveryProjectWarning| TargetWarning {
        r#type: warning.r#type,
        message: warning.message,
        file: warning.file,
    };
    let initial = discovered.warnings.into_iter();
    let mut warnings: Vec<_> = initial.map(convert_warning).collect();
    if args.framework == TestFramework::Kotlin {
        let requested: std::collections::BTreeSet<_> = args
            .files
            .iter()
            .map(|raw| relative_slash(&root, &resolve_input_file(&root, raw)))
            .collect();
        warnings.retain(|warning| requested.contains(&warning.file));
    }
    let mut unowned = Vec::new();
    for raw in &args.files {
        let abs = resolve_input_file(&root, raw);
        let rel = relative_slash(&root, &abs);
        // A .NET target with no project is the file-name fallback, not an owner.
        // A project that failed to load could be the owner it stands in for.
        let targets = discovered.targets_by_path.get(&abs).filter(|targets| {
            discovered.failed_projects.is_empty()
                || targets.iter().any(|target| target.config.is_some())
        });
        if let Some(targets) = targets {
            if args.framework == TestFramework::Cargo && targets.is_empty() {
                warnings.push(TargetWarning {
                    r#type: "cargo-target-unresolved".into(),
                    message: format!("No unambiguous enabled Cargo test target owns `{rel}`; no execution command was generated. Check the visible Cargo.toml and target entrypoints."),
                    file: rel.clone(),
                });
            }
            if args.framework == TestFramework::Vitest {
                if let Some(warning) = discovered.command_warnings.remove(&abs) {
                    warnings.push(convert_warning(warning));
                }
            }
            tests.push(TestTargetRow {
                test_file: rel,
                targets: targets.clone(),
            });
        } else if !config.filesystem.follow_build_output
            && javascript_dependency_framework(Some(args.framework))
            && crate::codebase::ts_source::build_output_candidate(&root, &abs, &config.filesystem)
        {
            warnings.push(TargetWarning {
                r#type: "build-output-imports-skipped".into(),
                message: crate::codebase::ts_source::BUILD_OUTPUT_SKIPPED.into(),
                file: rel,
            });
        } else if !discovered.failed_projects.is_empty() {
            unowned.push(rel);
        } else {
            let framework = runner.as_str();
            let message = if discovered.support.contains(&abs) {
                format!("`{rel}` holds no tests. Run the tests that `tests plan {framework} --changed-file {rel}` selects")
            } else {
                format!("`{rel}` is not owned by a {framework} test project")
            };
            warnings.push(TargetWarning {
                r#type: "unmatched-test".to_string(),
                message,
                file: rel,
            });
        }
    }
    if !unowned.is_empty() {
        unowned.sort();
        unowned.dedup();
        let files = unowned
            .iter()
            .map(|file| format!("`{file}`"))
            .collect::<Vec<_>>()
            .join(", ");
        let failed = discovered
            .failed_projects
            .iter()
            .map(|(project, reason)| format!("{project} ({reason})"))
            .collect::<Vec<_>>()
            .join("; ");
        bail!(
            "cannot resolve {} test targets for {files} because configured project(s) failed to load: {failed}",
            runner.as_str()
        );
    }
    let directories = &config.tests.vitest.working_directories;
    for row in &mut tests {
        directory::apply_directory(&root, &mut row.targets, directories);
    }
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    warnings
        .sort_by(|a, b| (&a.file, &a.r#type, &a.message).cmp(&(&b.file, &b.r#type, &b.message)));
    Ok(TestsTargetsReport {
        framework: runner.as_str().to_string(),
        tests,
        warnings,
    })
}

mod commands;
pub(super) mod directory;
pub(crate) use commands::command_list_size_exceeds;
pub(super) use commands::fits_cargo_command;
use commands::render_targets;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
use commands::target_command;
pub use commands::{commands_for_plan, ensure_plan_commands_available, shell_join};

impl TargetWarning {
    fn advisory(&self) -> bool {
        matches!(
            self.r#type.as_str(),
            "dotnet-msbuild-fallback" | "kotlin-task-unresolved" | "vitest-substring-filter"
        )
    }
}
