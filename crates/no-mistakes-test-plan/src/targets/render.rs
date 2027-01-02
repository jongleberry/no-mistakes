use anyhow::Result;
use no_mistakes_core::codebase::test_discovery::TestExecutionTarget;
use no_mistakes_core::tests::TargetsFormat;
use no_mistakes_impacted_checks::render::render_command;
use serde::Serialize;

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

impl TargetWarning {
    pub(super) fn advisory(&self) -> bool {
        matches!(
            self.r#type.as_str(),
            "dotnet-msbuild-fallback"
                | "go-module-not-in-go-work"
                | "go-work-unreadable"
                | "kotlin-task-unresolved"
                | "python-django-runner"
                | "python-django-setup"
                | "playwright-project-missing"
                | "playwright-suffix-filter"
                | "vitest-substring-filter"
        )
    }
}

pub(super) fn render_targets(report: &TestsTargetsReport, format: TargetsFormat) -> Result<String> {
    Ok(match format {
        TargetsFormat::Json => format!("{}\n", serde_json::to_string(report)?),
        TargetsFormat::CompactJson => {
            format!(
                "{}\n",
                no_mistakes_core::cli::to_compact_json_string(report)?
            )
        }
        TargetsFormat::Commands => {
            let mut commands = Vec::new();
            for row in &report.tests {
                for target in &row.targets {
                    commands.push(render_command(
                        target.cwd.as_deref(),
                        &target_command(target),
                    ));
                }
            }
            commands.sort();
            commands.dedup();
            commands
                .into_iter()
                .map(|command| format!("{command}\n"))
                .collect()
        }
        TargetsFormat::Paths => report
            .tests
            .iter()
            .map(|row| format!("{}\n", row.test_file))
            .collect(),
        TargetsFormat::Human => {
            let mut out = String::new();
            for row in &report.tests {
                out.push_str(&format!("{}\n", row.test_file));
                for target in &row.targets {
                    out.push_str(&format!(
                        "  {}\n",
                        render_command(target.cwd.as_deref(), &target_command(target))
                    ));
                }
            }
            for warning in &report.warnings {
                out.push_str(&format!("warning: {}: {}\n", warning.file, warning.message));
            }
            out
        }
    })
}

pub(super) fn target_command(target: &TestExecutionTarget) -> Vec<String> {
    let mut command = target.base_command.clone();
    command.extend(target.runner_args.iter().cloned());
    command
}
