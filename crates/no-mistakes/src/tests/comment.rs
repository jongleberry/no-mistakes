use crate::tests::CommentArgs;
use crate::tests::TestPlan;
use anyhow::{Context, Result};
use std::fs;
use std::process::ExitCode;

pub fn run(args: CommentArgs) -> Result<ExitCode> {
    let content = fs::read_to_string(&args.plan)
        .with_context(|| format!("Failed to read plan from {}", args.plan.display()))?;
    let plan = TestPlan::from_saved_json(&content)
        .context("Failed to parse plan JSON. Make sure it is a valid output of `tests plan`.")?;

    let markdown = render_markdown_plan(&plan);
    crate::invocation::commit_timeout()?;

    if let Some(ref out_path) = args.out {
        fs::write(out_path, &markdown).with_context(|| {
            format!("Failed to write markdown comment to {}", out_path.display())
        })?;
    } else {
        println!("{}", markdown);
    }

    Ok(ExitCode::SUCCESS)
}

const _: fn(CommentArgs) -> Result<ExitCode> = run;

fn escape_md_table_cell(s: &str) -> String {
    s.replace('|', "\\|").replace('\n', "<br>")
}

pub fn render_markdown_plan(plan: &TestPlan) -> String {
    markdown_with_files(plan, Default::default())
}

pub(super) fn markdown_with_files(plan: &TestPlan, files: super::WarningFiles) -> String {
    let mut out = String::new();
    write_markdown_plan(plan, &mut out, files).expect("writing to a string");
    out
}

pub(super) fn write_markdown_plan(
    plan: &TestPlan,
    out: &mut impl std::fmt::Write,
    files: super::WarningFiles,
) -> std::fmt::Result {
    out.write_str("# 🧪 Test Impact Analysis\n\n")?;

    if let Some(warning) = plan.unaccounted_warning(files) {
        writeln!(out, "⚠️ {warning}\n")?;
    }
    if plan.fallback_triggered {
        out.write_str("⚠️ **Fallback Triggered**\n")?;
        if let Some(ref reason) = plan.fallback_reason {
            writeln!(out, "- **Reason**: {}", reason)?;
        }
        out.write_char('\n')?;
    }

    if !plan.incomplete.is_empty() {
        out.write_str(
            "⚠️ **Incomplete dependency coverage**: `fallback_triggered` does not mean this plan is complete.\n",
        )?;
        for gap in &plan.incomplete {
            let files = gap
                .files
                .iter()
                .map(|file| format!("`{file}`"))
                .collect::<Vec<_>>()
                .join(", ");
            writeln!(out, "- **{}**: {files}", gap.kind)?;
        }
        out.write_str(
            "Pass `--base <pre-change revision>` when changed files include dependency manifests or lockfiles.\n\n",
        )?;
    }

    if plan.suite_instruction().is_none() {
        render_selected_tests(plan, out)?;
    }

    if !plan.warnings.is_empty() {
        writeln!(out, "## Warnings (Total: {})\n", plan.warnings.len())?;
        for w in &plan.warnings {
            let line = w.line.map(|line| format!(":{line}")).unwrap_or_default();
            writeln!(
                out,
                "- ⚠️ **{}**: {} (`{}{line}`)",
                w.r#type, w.message, w.file
            )?;
        }
        out.write_char('\n')?;
    }

    Ok(())
}

fn render_selected_tests(plan: &TestPlan, out: &mut impl std::fmt::Write) -> std::fmt::Result {
    write!(
        out,
        "## Selected Tests (Total: {})\n\n",
        plan.selected_tests.len()
    )?;
    if plan.selected_tests.is_empty() {
        out.write_str("No tests selected.\n\n")?;
    } else {
        out.write_str("| Test File | Confidence | Reason / Impact Chain |\n")?;
        out.write_str("| --- | --- | --- |\n")?;
        for test in &plan.selected_tests {
            write!(
                out,
                "| `{}` | {} | ",
                escape_md_table_cell(&test.test_file),
                test.confidence.display_emoji()
            )?;
            for (i, reason) in test.reasons.iter().enumerate() {
                if i > 0 {
                    out.write_str("<br><br>")?;
                }
                write!(
                    out,
                    "Connected to `{}` via:<br>`{}`",
                    escape_md_table_cell(&reason.changed_file),
                    escape_md_table_cell(&reason.path.join(" ➔ "))
                )?;
            }
            out.write_str(" |\n")?;
        }
        out.write_char('\n')?;
    }
    Ok(())
}
