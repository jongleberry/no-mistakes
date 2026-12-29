use super::{TargetsFormat, TestExecutionTarget, TestsTargetsReport};
use crate::tests::TestPlan;
use anyhow::{bail, Result};
use no_mistakes_impacted_checks::{SelectedTestTarget, TestTarget};

pub(super) fn render_targets(report: &TestsTargetsReport, format: TargetsFormat) -> Result<String> {
    Ok(match format {
        TargetsFormat::Json => format!("{}\n", serde_json::to_string(report)?),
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

fn render_command(cwd: Option<&str>, argv: &[String]) -> String {
    let command = shell_join(argv);
    match cwd {
        Some(dir) => format!("(cd {} && {command})", shell_quote(&format!("./{dir}"))),
        None => command,
    }
}

pub fn commands_for_plan(plan: &TestPlan) -> Vec<String> {
    let mut commands = Vec::new();
    // Cargo has already merged module filters. Native runners use the grouped
    // rows below so a full suite subsumes its individual class filters.
    for target in plan
        .execution_targets
        .iter()
        .filter(|t| t.runner == "cargo")
    {
        let mut command = target.base_command.clone();
        command.extend_from_slice(&target.runner_args);
        commands.push(shell_join(&command));
    }
    let merged_cargo = !commands.is_empty();
    for (row, cwd) in plan.rows_with_directory() {
        if merged_cargo && row.target.runner == "cargo" {
            continue;
        }
        let mut command = row.target.base_command.to_vec();
        command.extend_from_slice(row.target.runner_args);
        commands.push(render_command(cwd, &command));
    }
    commands.sort();
    commands.dedup();
    commands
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

pub fn shell_join(command: &[String]) -> String {
    command
        .iter()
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

fn shell_quote(token: &str) -> String {
    let safe = !token.is_empty()
        && token.chars().all(|c| {
            c.is_ascii_alphanumeric()
                || matches!(c, '_' | '-' | '.' | '/' | ':' | '=' | '@' | ',' | '+')
        });
    if safe {
        token.to_string()
    } else {
        format!("'{}'", token.replace('\'', "'\\''"))
    }
}

impl TestPlan {
    pub(crate) fn execution_rows(&self) -> impl Iterator<Item = SelectedTestTarget<'_>> {
        self.rows_with_directory().map(|(row, _)| row)
    }

    fn rows_with_directory(&self) -> impl Iterator<Item = (SelectedTestTarget<'_>, Option<&str>)> {
        let individual = self
            .selected_tests
            .iter()
            .filter(|test| test.native_scope.full_suite.is_none())
            .flat_map(|test| {
                test.targets.iter().map(move |target| {
                    (
                        SelectedTestTarget {
                            test_file: &test.test_file,
                            target: TestTarget {
                                runner: &target.runner,
                                config: target.config.as_deref(),
                                project: target.project.as_deref(),
                                base_command: &target.base_command,
                                runner_args: &target.runner_args,
                            },
                        },
                        target.cwd.as_deref(),
                    )
                })
            });
        let native = self
            .execution_targets
            .iter()
            .filter(|group| matches!(group.runner.as_str(), "swift" | "dotnet"))
            .flat_map(|group| {
                group.test_files.iter().map(move |file| {
                    (
                        SelectedTestTarget {
                            test_file: file,
                            target: TestTarget {
                                runner: &group.runner,
                                config: group.config.as_deref(),
                                project: group.project.as_deref(),
                                base_command: &group.base_command,
                                runner_args: &group.runner_args,
                            },
                        },
                        None,
                    )
                })
            });
        individual.chain(native)
    }
}
