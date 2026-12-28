use crate::tests::comment::render_markdown_plan;
use crate::tests::{PlanFormat, TestPlan};
use anyhow::Result;
use std::fmt::Write;

mod explain;

/// Only text formats need a prepared buffer. JSON is emitted directly after
/// the deadline commits, so a timeout cannot leave half a document on stdout.
pub(super) enum Output<'a> {
    Json(&'a TestPlan),
    Text(String),
}

impl Output<'_> {
    pub(super) fn write(self, mut out: impl std::io::Write) -> Result<()> {
        match self {
            Self::Json(plan) => {
                serde_json::to_writer(&mut out, plan)?;
                writeln!(out)?;
            }
            Self::Text(text) => out.write_all(text.as_bytes())?,
        }
        out.flush()?;
        Ok(())
    }
}

pub(super) fn prepare<'a>(
    plan: &'a TestPlan,
    format: PlanFormat,
    command_name: &str,
) -> Result<Output<'a>> {
    if let Some(reason) = plan.suite_instruction() {
        if matches!(format, PlanFormat::Paths | PlanFormat::Commands) {
            anyhow::bail!("{reason} Use --full-suite-threshold off for individual tests.");
        }
        if matches!(format, PlanFormat::Explain) {
            return Ok(Output::Text(format!("{reason}\n")));
        }
    }
    let mut output = String::new();
    match format {
        PlanFormat::Json => return Ok(Output::Json(plan)),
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
    Ok(Output::Text(output))
}

#[cfg(test)]
pub(crate) fn render(plan: &TestPlan, format: PlanFormat, command_name: &str) -> Result<String> {
    let mut out = Vec::new();
    prepare(plan, format, command_name)?.write(&mut out)?;
    Ok(String::from_utf8(out)?)
}
