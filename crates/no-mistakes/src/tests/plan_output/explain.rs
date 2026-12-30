use super::TestPlan;
use crate::tests::{ImpactEdgeDetail, ImpactReason};
use anyhow::Result;
use std::fmt::Write;

pub(super) fn render(plan: &TestPlan, output: &mut impl Write) -> Result<()> {
    let detailed = plan.suite_instruction().is_none();
    if detailed {
        let count = plan.selected_tests.len();
        writeln!(output, "Test plan: {count} selected test(s)")?;
    }
    if plan.fallback_triggered {
        writeln!(output, "Fallback: triggered")?;
        if let Some(reason) = &plan.fallback_reason {
            writeln!(output, "Fallback reason: {reason}")?;
        }
    } else {
        writeln!(output, "Fallback: not triggered")?;
    }
    if let Some(warning) = plan.unaccounted_warning(crate::tests::WarningFiles::All) {
        writeln!(output, "Warning: {warning}")?;
    }
    if let Some(inventory) = &plan.inventory {
        render_inventory(inventory, output)?;
    }
    if !plan.incomplete.is_empty() {
        writeln!(output, "Incomplete dependency coverage:")?;
        for gap in &plan.incomplete {
            writeln!(output, "- {} ({})", gap.kind, gap.files.join(", "))?;
        }
        writeln!(
            output,
            "Pass --base <pre-change revision> before treating dependency coverage as complete."
        )?;
    }
    render_changed_files(plan, output)?;
    if detailed {
        render_selected_tests(plan, output)?;
    }
    render_warnings(plan, output)
}

fn render_inventory(
    inventory: &crate::tests::PlanInventory,
    output: &mut impl Write,
) -> Result<()> {
    let scope = match inventory.scope {
        crate::tests::PlanInventoryScope::Repository => "repository",
        crate::tests::PlanInventoryScope::Projects => "projects",
    };
    let mut parts = Vec::new();
    for (label, count) in [
        ("repository", inventory.sources.repository),
        ("projects", inventory.sources.projects),
        ("runner-tests", inventory.sources.runner_tests),
        ("runner-setups", inventory.sources.runner_setups),
        ("framework-scope", inventory.sources.framework_scope),
        ("imports", inventory.sources.imports),
        ("explicit", inventory.sources.explicit_inputs),
    ] {
        if count > 0 {
            parts.push(format!("{label}: {count}"));
        }
    }
    if inventory.skipped_files > 0 {
        parts.push(format!("skipped: {}", inventory.skipped_files));
    }
    if parts.is_empty() {
        writeln!(
            output,
            "Inventory ({scope}): {} file(s)",
            inventory.total_files
        )?;
    } else {
        let joined = parts.join(", ");
        writeln!(
            output,
            "Inventory ({scope}): {} file(s) ({joined})",
            inventory.total_files
        )?;
    }
    Ok(())
}

fn render_changed_files(plan: &TestPlan, output: &mut impl Write) -> Result<()> {
    let mut changed_files = plan.changed_files.iter().collect::<Vec<_>>();
    changed_files.sort();
    changed_files.dedup();
    writeln!(output, "\nChanged files ({}):", changed_files.len())?;
    if changed_files.is_empty() {
        writeln!(output, "- None")?;
    } else {
        for changed_file in changed_files {
            writeln!(output, "- {changed_file}")?;
        }
    }
    Ok(())
}

fn render_selected_tests(plan: &TestPlan, output: &mut impl Write) -> Result<()> {
    let mut selected = plan.selected_tests.iter().collect::<Vec<_>>();
    selected.sort_by(|left, right| left.test_file.cmp(&right.test_file));
    if selected.is_empty() {
        writeln!(output, "\nNo tests selected.")?;
    }
    for test in selected {
        writeln!(output, "\nTest: {}", test.test_file)?;
        writeln!(output, "Confidence: {}", test.confidence.display_emoji())?;
        let mut reasons = test.reasons.iter().collect::<Vec<_>>();
        reasons.sort_by(|left, right| {
            (&left.changed_file, &left.path, &left.via)
                .cmp(&(&right.changed_file, &right.path, &right.via))
                .then_with(|| {
                    format!("{:?}", left.via_details).cmp(&format!("{:?}", right.via_details))
                })
        });
        for reason in reasons {
            writeln!(output, "Reason: {}", reason.changed_file)?;
            writeln!(output, "  Path: {}", path(reason))?;
        }
    }
    Ok(())
}

fn render_warnings(plan: &TestPlan, output: &mut impl Write) -> Result<()> {
    let mut warnings = plan.warnings.iter().collect::<Vec<_>>();
    warnings.sort_by(|left, right| {
        (&left.file, left.line, &left.r#type, &left.message).cmp(&(
            &right.file,
            right.line,
            &right.r#type,
            &right.message,
        ))
    });
    if !warnings.is_empty() {
        writeln!(output, "\nWarnings ({}):", warnings.len())?;
        for warning in warnings {
            let location = warning.line.map_or_else(
                || warning.file.clone(),
                |line| format!("{}:{line}", warning.file),
            );
            writeln!(
                output,
                "- {} ({location}): {}",
                warning.r#type, warning.message
            )?;
        }
    }
    Ok(())
}

fn path(reason: &ImpactReason) -> String {
    if reason.path.len() == 1 && reason.via.iter().any(|via| via == "self") {
        return format!("`{}` (self-selected)", reason.path[0]);
    }

    let mut rendered = Vec::with_capacity(reason.path.len().saturating_mul(2));
    for (index, node) in reason.path.iter().enumerate() {
        rendered.push(format!("`{node}`"));
        // Edge labels belong between adjacent path nodes. A self-selection
        // reason has one node and is rendered above as node provenance rather
        // than as an edge leading nowhere.
        if index + 1 < reason.path.len() {
            if let Some(via) = reason.via.get(index) {
                rendered.push(format!(
                    "[{}]",
                    display_via(via, reason.via_details.get(index).and_then(Option::as_ref))
                ));
            }
        }
    }
    rendered.join(" ➔ ")
}

fn display_via(via: &str, detail: Option<&ImpactEdgeDetail>) -> String {
    match detail {
        Some(ImpactEdgeDetail::VitestSetup { field }) => format!("{via} ({field})"),
        Some(ImpactEdgeDetail::Resource {
            consumer_file,
            call_sites,
        }) if !call_sites.is_empty() => {
            format!(
                "{via} ({consumer_file}: {})",
                call_sites
                    .iter()
                    .map(|site| format!("{} line {}", site.call_kind, site.line))
                    .collect::<Vec<_>>()
                    .join(", ")
            )
        }
        Some(ImpactEdgeDetail::Resource { consumer_file, .. }) => {
            format!("{via} ({consumer_file})")
        }
        Some(ImpactEdgeDetail::JsonAssetKey { keys }) => format!("{via} ({})", keys.join(", ")),
        None => via.to_string(),
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "explain_tests.rs"]
mod tests;
