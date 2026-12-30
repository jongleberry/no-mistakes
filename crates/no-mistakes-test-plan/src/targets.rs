use anyhow::{bail, Context, Result};
use no_mistakes_core::codebase::analysis_session::AnalysisSession;
use no_mistakes_core::codebase::test_discovery::discover_tests_with_snapshot;
use no_mistakes_core::codebase::testing_analysis::discovered_tests::DiscoveryProjectWarning;
use no_mistakes_core::tests::prepared_plan::{
    javascript_dependency_framework, test_runner as runner_for,
};
use no_mistakes_core::tests::{TargetsArgs, TargetsFormat, TestFramework};
use std::process::ExitCode;

mod paths;
#[cfg(test)]
mod tests;
use paths::{relative_slash, resolve_input_file};

pub fn run(args: TargetsArgs) -> Result<ExitCode> {
    let report = generate_targets(&args)?;
    let format = args
        .format
        .filter(|_| !args.json)
        .unwrap_or(TargetsFormat::Json);
    if matches!(format, TargetsFormat::Commands) && report.warnings.iter().any(|w| !w.advisory()) {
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
    no_mistakes_core::invocation::commit_timeout()?;
    if matches!(format, TargetsFormat::Commands | TargetsFormat::Paths) {
        for warning in report.warnings.iter().filter(|w| w.advisory()) {
            eprintln!("warning: {}: {}", warning.file, warning.message);
        }
    }
    print!("{output}");
    Ok(ExitCode::SUCCESS)
}

pub fn generate_targets(args: &TargetsArgs) -> Result<TestsTargetsReport> {
    let cwd = std::env::current_dir().context("cwd must be accessible")?;
    let root = no_mistakes_core::cli::resolve_optional_root(Some(&args.root), &cwd);
    let root = no_mistakes_core::codebase::ts_resolver::normalize_path(&root);
    let root = root.canonicalize().unwrap_or(root);
    let session = AnalysisSession::new(no_mistakes_core::diagnostics::current());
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
            if let Some(warning) = discovered.command_warnings.remove(&abs) {
                warnings.push(convert_warning(warning));
            }
            tests.push(TestTargetRow {
                test_file: rel,
                targets: targets.clone(),
            });
        } else if !config.filesystem.follow_build_output
            && javascript_dependency_framework(Some(args.framework))
            && no_mistakes_core::codebase::ts_source::build_output_candidate(
                &root,
                &abs,
                &config.filesystem,
            )
        {
            warnings.push(TargetWarning {
                r#type: "build-output-imports-skipped".into(),
                message: no_mistakes_core::codebase::ts_source::BUILD_OUTPUT_SKIPPED.into(),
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
        no_mistakes_core::tests::targets_directory::apply_directory(
            &root,
            &mut row.targets,
            directories,
        );
    }
    tests.sort_by(|a, b| a.test_file.cmp(&b.test_file));
    warnings
        .sort_by(|a, b| (&a.file, &a.r#type, &a.message).cmp(&(&b.file, &b.r#type, &b.message)));
    warnings.dedup();
    Ok(TestsTargetsReport {
        framework: runner.as_str().to_string(),
        tests,
        warnings,
    })
}

mod render;
pub use no_mistakes_core::tests::targets_commands::{
    commands_for_plan, ensure_plan_commands_available, shell_join,
};
use render::render_targets;
#[cfg(test)]
use render::target_command;
pub use render::{TargetWarning, TestTargetRow, TestsTargetsReport};
