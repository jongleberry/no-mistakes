use crate::tests::comment::render_markdown_plan;
use crate::tests::{PlanFormat, TestPlan, Warning};
use anyhow::Result;
use std::fmt::Write;

mod explain;

impl Warning {
    /// Whether a list of paths or commands is misleading without this warning.
    pub(crate) fn belongs_beside_plain_output(&self) -> bool {
        matches!(
            self.r#type.as_str(),
            "dotnet-msbuild-fallback"
                | "go-module-not-in-go-work"
                | "go-work-unreadable"
                | "unreadable-launch-folder"
        )
    }
}

pub(crate) fn render(plan: &TestPlan, format: PlanFormat, command_name: &str) -> Result<String> {
    let mut output = String::new();
    match format {
        PlanFormat::Json => writeln!(output, "{}", serde_json::to_string(plan)?)?,
        PlanFormat::Paths => {
            for test in &plan.selected_tests {
                writeln!(output, "{}", test.test_file)?;
            }
        }
        PlanFormat::Commands => {
            super::targets::ensure_plan_commands_available(plan, command_name)?;
            for command in super::targets::commands_for_plan(plan) {
                writeln!(output, "{command}")?;
            }
        }
        PlanFormat::Explain => explain::render(plan, &mut output)?,
        PlanFormat::Markdown | PlanFormat::Md => {
            writeln!(output, "{}", render_markdown_plan(plan))?;
        }
    }
    Ok(output)
}
