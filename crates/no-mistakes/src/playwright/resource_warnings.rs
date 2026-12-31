use super::{warning_key, Warning, WarningKey};
use crate::codebase::dependencies::graph::DepGraph;
use crate::tests::{TestFramework, WarningFiles};
use std::collections::HashSet;
use std::path::Path;

const MAX_INDIVIDUAL_DYNAMIC_WARNINGS: usize = 3;
const DYNAMIC_RESOURCE_PREFIX: &str = "Dynamic filesystem resource ";

fn resource_trigger_setting(framework: Option<TestFramework>) -> String {
    match framework {
        Some(framework) => format!(
            "`testPlan.{}.fullSuiteTriggers`",
            crate::tests::plan_config::framework_name(framework)
        ),
        None => "`testPlan.<framework>.fullSuiteTriggers`".to_string(),
    }
}

/// Except for unreadable pages, surface only calls in a changed file or a
/// reached graph path. Unresolved calls deliberately have no graph edge,
/// so they are warnings rather than a fallback signal.
pub fn push_resource_diagnostics(
    graph: &DepGraph,
    root: &Path,
    file: &Path,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    push_resource_diagnostics_for_framework(graph, root, file, None, warnings, seen);
}

/// Same as [`push_resource_diagnostics`], naming the active runner's trigger setting.
pub fn push_resource_diagnostics_for_framework(
    graph: &DepGraph,
    root: &Path,
    file: &Path,
    framework: Option<TestFramework>,
    warnings: &mut Vec<Warning>,
    seen: &mut HashSet<WarningKey>,
) {
    if graph.resource_diagnostics().is_empty() {
        return;
    }
    let normalized = no_mistakes::codebase::ts_resolver::normalize_path(file);
    let setting = resource_trigger_setting(framework);
    use no_mistakes::codebase::ts_resources::ResourceDiagnosticKind;
    for diagnostic in graph.plan_resource_diagnostics(&normalized) {
        let relative =
            no_mistakes::codebase::ts_source::relative_slash_path(root, &diagnostic.consumer);
        let line = u32::try_from(diagnostic.line).unwrap_or(u32::MAX);
        let (kind, what, problem, fix) = match diagnostic.kind {
            ResourceDiagnosticKind::DynamicPath => (
                "dynamic-resource-path",
                "Dynamic filesystem resource path",
                "resolved statically",
                "use a static path",
            ),
            ResourceDiagnosticKind::DynamicPattern => (
                "dynamic-resource-pattern",
                "Dynamic filesystem resource pattern",
                "resolved statically",
                "use a literal glob pattern",
            ),
            ResourceDiagnosticKind::DynamicCwd => (
                "dynamic-resource-cwd",
                "Dynamic filesystem resource cwd",
                "resolved statically",
                "use a literal cwd",
            ),
            ResourceDiagnosticKind::UnreadableHtmlBundle => (
                "unreadable-html-bundle",
                "Bundled HTML page referenced",
                "read, so its module scripts are unknown",
                "make the page readable",
            ),
            ResourceDiagnosticKind::UnsupportedPattern => (
                "unsupported-resource-pattern",
                "Filesystem glob pattern",
                "parsed, so the files it reads are unknown",
                "correct its brackets, braces and ranges, write a literal `[` as `[[]`,",
            ),
        };
        let location = match diagnostic.kind {
            ResourceDiagnosticKind::DynamicPath => String::new(),
            _ => format!(" in `{relative}` at line {line}"),
        };
        let warning = Warning {
            r#type: kind.to_string(),
            message: format!("{what}{location} cannot be {problem}; {fix} or configure {setting}."),
            file: relative,
            line: Some(line),
        };
        if seen.insert(warning_key(&warning)) {
            warnings.push(warning);
        }
    }
}

fn is_groupable_dynamic_warning(warning: &Warning) -> bool {
    matches!(
        warning.r#type.as_str(),
        "dynamic-resource-path" | "dynamic-resource-pattern" | "dynamic-resource-cwd"
    ) && warning.line.is_some()
        && warning.message.starts_with(DYNAMIC_RESOURCE_PREFIX)
}

/// Collapse computed filesystem resource warnings of the same kind when more
/// than three call sites are reached in one plan, leaving manual-mock and other
/// warnings untouched.
pub fn group_dynamic_resource_warnings(
    warnings: &mut Vec<Warning>,
    framework: Option<TestFramework>,
    warning_files: WarningFiles,
) {
    let setting = resource_trigger_setting(framework);
    let mut kept = Vec::with_capacity(warnings.len());
    let mut paths = Vec::new();
    let mut patterns = Vec::new();
    let mut cwds = Vec::new();
    for warning in warnings.drain(..) {
        if is_groupable_dynamic_warning(&warning) {
            match warning.r#type.as_str() {
                "dynamic-resource-path" => paths.push(warning),
                "dynamic-resource-pattern" => patterns.push(warning),
                _ => cwds.push(warning),
            }
        } else {
            kept.push(warning);
        }
    }
    for (kind, noun, fix, mut group) in [
        (
            "dynamic-resource-path",
            "Dynamic filesystem resource paths",
            "use a static path",
            paths,
        ),
        (
            "dynamic-resource-pattern",
            "Dynamic filesystem resource patterns",
            "use a literal glob pattern",
            patterns,
        ),
        (
            "dynamic-resource-cwd",
            "Dynamic filesystem resource cwds",
            "use a literal cwd",
            cwds,
        ),
    ] {
        if group.len() <= MAX_INDIVIDUAL_DYNAMIC_WARNINGS {
            kept.extend(group);
            continue;
        }
        group.sort_by(|a, b| (&a.file, a.line).cmp(&(&b.file, b.line)));
        let count = group.len();
        let first = &group[0];
        let locations = group
            .iter()
            .filter_map(|w| w.line.map(|line| format!("`{}:{line}`", w.file)));
        let list = if matches!(warning_files, WarningFiles::All) {
            locations.collect::<Vec<_>>().join(", ")
        } else {
            let shown = locations
                .take(MAX_INDIVIDUAL_DYNAMIC_WARNINGS)
                .collect::<Vec<_>>()
                .join(", ");
            let runner = framework
                .map(|fw| format!(" {}", crate::tests::plan_config::framework_name(fw)))
                .unwrap_or_default();
            format!(
                "{shown} and {} more (see all {count} with `no-mistakes tests plan{runner} --format explain` using the same inputs)",
                count - MAX_INDIVIDUAL_DYNAMIC_WARNINGS
            )
        };
        kept.push(Warning {
            r#type: kind.to_string(),
            message: format!(
                "{noun} at {count} reached call sites ({list}) cannot be resolved statically; {fix} or configure {setting}."
            ),
            file: first.file.clone(),
            line: first.line,
        });
    }
    *warnings = kept;
}
