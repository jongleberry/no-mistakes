//! Human and Markdown output of `react usages`.

use crate::react_traits::report::types::{Callsite, UsagesReport};
use std::fmt::Write as _;

pub(super) fn target_label(report: &UsagesReport) -> String {
    match &report.target.symbol {
        Some(symbol) => format!("{}#{}", report.target.file, symbol),
        None => report.target.file.clone(),
    }
}

pub(super) fn callsite_props(callsite: &Callsite) -> String {
    let mut parts = callsite.props.clone();
    if callsite.has_spread {
        parts.push("...".to_string());
    }
    parts.join(", ")
}

pub fn print_usages(report: &UsagesReport) {
    print!("{}", render_usages(report));
}

pub(super) fn render_usages(report: &UsagesReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "{}", target_label(report));
    let _ = writeln!(out, "  callsites:");
    for callsite in &report.callsites {
        let _ = writeln!(
            out,
            "    {}:{} <{}> [{}]",
            callsite.file,
            callsite.line,
            callsite.component,
            callsite_props(callsite)
        );
    }
    render_usages_section(&mut out, "stories", report.stories.as_deref());
    render_usages_section(&mut out, "tests", report.tests.as_deref());
    render_usages_section(&mut out, "propTypes", report.prop_types.as_deref());
    if let Some(error) = &report.prop_types_error {
        let _ = writeln!(out, "    unknown: {error}");
    }
    out
}

fn render_usages_section(out: &mut String, label: &str, items: Option<&[String]>) {
    if let Some(items) = items {
        let _ = writeln!(out, "  {label}:");
        for item in items {
            let _ = writeln!(out, "    {item}");
        }
    }
}

pub fn print_usages_md(report: &UsagesReport) {
    print!("{}", render_usages_md(report));
}

pub(super) fn render_usages_md(report: &UsagesReport) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "# React usages: `{}`", target_label(report));
    let _ = writeln!(out, "## Callsites");
    for callsite in &report.callsites {
        let _ = writeln!(
            out,
            "- `{}:{}` `<{}>` ({})",
            callsite.file,
            callsite.line,
            callsite.component,
            callsite_props(callsite)
        );
    }
    render_usages_md_section(&mut out, "Stories", report.stories.as_deref());
    render_usages_md_section(&mut out, "Tests", report.tests.as_deref());
    render_usages_md_section(&mut out, "Prop types", report.prop_types.as_deref());
    if let Some(error) = &report.prop_types_error {
        let _ = writeln!(out, "Unknown: {error}");
    }
    out
}

fn render_usages_md_section(out: &mut String, label: &str, items: Option<&[String]>) {
    if let Some(items) = items {
        let _ = writeln!(out, "## {label}");
        for item in items {
            let _ = writeln!(out, "- `{item}`");
        }
    }
}
