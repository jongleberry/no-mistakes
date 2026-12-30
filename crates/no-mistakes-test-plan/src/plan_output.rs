use super::plan::size::ReportSizeLimit;
use anyhow::Result;
use no_mistakes_core::tests::comment_render::write_markdown_plan;
use no_mistakes_core::tests::targets_commands;
use no_mistakes_core::tests::{PlanFormat, TestPlan};
use std::fmt::Write;

mod explain;

/// Only text formats need a prepared buffer. JSON is emitted directly after
/// the deadline commits, so a timeout cannot leave half a document on stdout.
pub enum Output<'a> {
    Json(&'a TestPlan),
    CompactJson(&'a TestPlan),
    Text(String),
}

impl Output<'_> {
    pub fn write(self, mut out: impl std::io::Write) -> Result<()> {
        match self {
            Self::Json(plan) => {
                serde_json::to_writer(&mut out, plan)?;
                writeln!(out)?;
            }
            Self::CompactJson(plan) => {
                no_mistakes_core::cli::write_compact_json(&mut out, plan)?;
            }
            Self::Text(text) => out.write_all(text.as_bytes())?,
        }
        out.flush()?;
        Ok(())
    }
}

pub fn prepare<'a>(
    plan: &'a TestPlan,
    format: PlanFormat,
    command_name: &str,
    files: no_mistakes_core::tests::WarningFiles,
) -> Result<Output<'a>> {
    if matches!(format, PlanFormat::Paths | PlanFormat::Commands) {
        if let Some(reason) = plan.suite_instruction() {
            anyhow::bail!("{reason} Use --full-suite-threshold off for individual tests.");
        }
    }
    let mut output = String::new();
    if format == PlanFormat::Json {
        return Ok(Output::Json(plan));
    }
    if format == PlanFormat::CompactJson {
        return Ok(Output::CompactJson(plan));
    }
    render_text(plan, format, command_name, files, &mut output)?;
    Ok(Output::Text(output))
}

fn render_text(
    plan: &TestPlan,
    format: PlanFormat,
    command_name: &str,
    files: no_mistakes_core::tests::WarningFiles,
    output: &mut impl Write,
) -> Result<()> {
    match format {
        PlanFormat::Json | PlanFormat::CompactJson => unreachable!(),
        PlanFormat::Paths => {
            for test in &plan.selected_tests {
                writeln!(output, "{}", test.test_file)?;
            }
        }
        PlanFormat::Commands => {
            targets_commands::ensure_plan_commands_available(plan, command_name)?;
            for command in targets_commands::commands_for_plan(plan) {
                writeln!(output, "{command}")?;
            }
        }
        PlanFormat::Explain => explain::render(plan, output)?,
        PlanFormat::Markdown | PlanFormat::Md => {
            write_markdown_plan(plan, output, files)?;
            writeln!(output)?;
        }
    }
    Ok(())
}

#[cfg(any(test, feature = "test-support"))]
pub fn render(plan: &TestPlan, format: PlanFormat, command_name: &str) -> Result<String> {
    let mut out = Vec::new();
    prepare(plan, format, command_name, Default::default())?.write(&mut out)?;
    Ok(String::from_utf8(out)?)
}

struct Text {
    output: String,
    remaining: usize,
    exceeded: bool,
}

impl Write for Text {
    fn write_str(&mut self, text: &str) -> std::fmt::Result {
        let units = if text.is_ascii() {
            text.len()
        } else {
            text.encode_utf16().count()
        };
        let Some(left) = self.remaining.checked_sub(units) else {
            self.exceeded = true;
            return Err(std::fmt::Error);
        };
        self.remaining = left;
        self.output.push_str(text);
        Ok(())
    }
}

pub(super) fn limited(
    plan: &mut TestPlan,
    format: PlanFormat,
    limit: ReportSizeLimit,
    files: no_mistakes_core::tests::WarningFiles,
) -> Result<Option<String>> {
    if matches!(format, PlanFormat::Json) {
        limit.check_cli_json(plan)?;
        return Ok(None);
    }
    if matches!(format, PlanFormat::CompactJson) {
        limit.check_cli_compact_json(plan)?;
        return Ok(None);
    }
    if matches!(format, PlanFormat::Commands)
        && plan.suite_instruction().is_none()
        && limit.0 != usize::MAX
    {
        targets_commands::ensure_plan_commands_available(plan, "tests plan")?;
        if targets_commands::command_list_size_exceeds(plan, limit.0) {
            limit.compact(plan);
            anyhow::bail!(
                "{} Use --report-size-limit off for individual tests.",
                plan.fallback_reason.as_deref().unwrap_or_default()
            );
        }
    }
    if plan.suite_instruction().is_none() && limit.0 != usize::MAX {
        let mut text = Text {
            output: String::new(),
            remaining: limit.0,
            exceeded: false,
        };
        let result = render_text(plan, format, "tests plan", files, &mut text);
        if !text.exceeded {
            result?;
            return Ok(Some(text.output));
        }
        limit.compact(plan);
        if matches!(format, PlanFormat::Paths | PlanFormat::Commands) {
            anyhow::bail!(
                "{} Use --report-size-limit off for individual tests.",
                plan.fallback_reason.as_deref().unwrap_or_default()
            );
        }
    }
    Ok(None)
}
