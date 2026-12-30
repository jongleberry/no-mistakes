use super::{TargetsFormat, TestExecutionTarget, TestsTargetsReport};
use crate::tests::TestPlan;
use anyhow::{bail, Result};
use no_mistakes_impacted_checks::{render::render_command, SelectedTestTarget, TestTarget};

#[path = "commands/list.rs"]
mod list;
#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
pub(crate) use list::command_list_size;
pub(crate) use list::command_list_size_exceeds;
pub use list::commands_for_plan;

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "commands/list_tests.rs"]
mod list_tests;

pub(super) fn render_targets(report: &TestsTargetsReport, format: TargetsFormat) -> Result<String> {
    Ok(match format {
        TargetsFormat::Json => format!("{}\n", serde_json::to_string(report)?),
        TargetsFormat::CompactJson => {
            format!("{}\n", no_mistakes::cli::to_compact_json_string(report)?)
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

pub fn ensure_plan_commands_available(plan: &TestPlan, command: &str) -> Result<()> {
    if plan
        .selected_tests
        .iter()
        .any(|test| test.targets.is_empty())
    {
        bail!(
            "`{command} --format commands` requires selected tests to include framework execution targets.\n"
        );
    }
    Ok(())
}

pub(super) fn target_command(target: &TestExecutionTarget) -> Vec<String> {
    let mut command = target.base_command.clone();
    command.extend(target.runner_args.iter().cloned());
    command
}

pub use no_mistakes_impacted_checks::render::shell_join;
use no_mistakes_impacted_checks::render::shell_quote;

pub(super) fn shell_join_iter<'a>(tokens: impl Iterator<Item = &'a String>) -> String {
    tokens
        .map(|token| shell_quote(token))
        .collect::<Vec<_>>()
        .join(" ")
}

pub(in crate::tests) fn fits_cargo_command(
    base_command: &[String],
    runner_args: &[String],
) -> bool {
    // Leave headroom below cmd.exe's 8,191-character limit. Count the full
    // rendered command in UTF-16, including separators and shell quoting.
    const MAX_COMMAND_UNITS: usize = 8_000;
    shell_join(base_command).encode_utf16().count()
        + 1
        + shell_join(runner_args).encode_utf16().count()
        <= MAX_COMMAND_UNITS
}

fn shell_token_safe(token: &str) -> bool {
    !token.is_empty()
        && token.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '-' | '.' | '/' | ':' | '=' | '@' | ',' | '+')
        })
}

fn shell_quote_units(token: &str) -> usize {
    if shell_token_safe(token) {
        token.encode_utf16().count()
    } else {
        token.encode_utf16().count() + 2 + 3 * token.matches('\'').count()
    }
}

impl TestPlan {
    pub(crate) fn execution_rows(&self) -> impl Iterator<Item = SelectedTestTarget<'_>> {
        let individual = self
            .selected_tests
            .iter()
            .filter(|test| test.native_scope.full_suite.is_none())
            .flat_map(|test| {
                test.targets.iter().map(move |target| SelectedTestTarget {
                    cwd: target.cwd.as_deref(),
                    test_file: &test.test_file,
                    target: TestTarget {
                        runner: &target.runner,
                        config: target.config.as_deref(),
                        project: target.project.as_deref(),
                        base_command: &target.base_command,
                        runner_args: &target.runner_args,
                    },
                })
            });
        let native = self
            .execution_targets
            .iter()
            .filter(|group| matches!(group.runner.as_str(), "swift" | "dotnet"))
            .flat_map(|group| {
                group.test_files.iter().map(move |file| SelectedTestTarget {
                    cwd: group.cwd.as_deref(),
                    test_file: file,
                    target: TestTarget {
                        runner: &group.runner,
                        config: group.config.as_deref(),
                        project: group.project.as_deref(),
                        base_command: &group.base_command,
                        runner_args: &group.runner_args,
                    },
                })
            });
        individual.chain(native)
    }
}
