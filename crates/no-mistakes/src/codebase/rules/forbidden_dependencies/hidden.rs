//! Dart directives that lead nowhere, and so can hide a forbidden dependency.
use super::RULE_ID;
use crate::codebase::dependencies::graph::DepGraph;
use crate::codebase::dependencies::EdgeKind;
use crate::codebase::lang_frontends::DartGap;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::ts_source::relative_slash_path;
use crate::config::v2::NoMistakesConfig;
use no_mistakes_rule_kernel::file_diagnostics::{route_application, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::{BTreeMap, HashSet};
use std::path::Path;

/// The importers that the message for a folder names.
const SHOWN: usize = 3;

/// A reached Dart file with such a directive can depend on a forbidden file, but
/// nothing proves it. The target sets these findings apart.
pub(super) fn find(
    root: &Path,
    graph: &DepGraph,
    reached: &crate::fx::PathSet,
    allowed: Option<&HashSet<EdgeKind>>,
    anchor: &ConfigAnchor,
) -> Vec<RuleFinding> {
    if allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::DartImport)) {
        return Vec::new();
    }
    let mut findings = Vec::new();
    let mut folders = BTreeMap::<&Path, Vec<&DartGap>>::new();
    let gaps = graph.dart.gaps().iter();
    for gap in gaps.filter(|gap| gap.hides_dependency() && reached.contains(&gap.file)) {
        match gap.ignored.as_deref().and_then(Path::parent) {
            Some(folder) => folders.entry(folder).or_default().push(gap),
            None => findings.push(directive(root, gap)),
        }
    }
    for (folder, gaps) in folders {
        findings.push(match gaps[..] {
            [gap] => directive(root, gap),
            _ => ignored_folder(root, folder, &gaps, anchor),
        });
    }
    findings
}

fn directive(root: &Path, gap: &DartGap) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_string(),
        file: relative_slash_path(root, &gap.file),
        line: gap.line as usize,
        message: format!(
            "Dart dependency that cannot be checked: {}. {}",
            gap.detail,
            gap.ways_out()
        ),
        import: None,
        target: Some("unanalyzable".to_string()),
    }
}

/// One finding for all imports of generated files in a folder. It is on the rule
/// in the config: on one import, a comment that disables that line would hide the
/// others too.
fn ignored_folder(
    root: &Path,
    folder: &Path,
    gaps: &[&DartGap],
    anchor: &ConfigAnchor,
) -> RuleFinding {
    let shown = gaps.iter().take(SHOWN);
    let shown = shown.map(|gap| format!("`{}:{}`", relative_slash_path(root, &gap.file), gap.line));
    let mut places = shown.collect::<Vec<_>>().join(", ");
    if gaps.len() > SHOWN {
        places.push_str(&format!(" and {} more", gaps.len() - SHOWN));
    }
    let message = format!(
        "Dart dependencies that cannot be checked: {} directives name files in `{}` that are \
         there, but Git ignores them ({places}). {}",
        gaps.len(),
        relative_slash_path(root, folder),
        gaps[0].ways_out()
    );
    let line = anchor.option_line("unanalyzable");
    anchor.emit(RULE_ID, line, message, None, Some("unanalyzable".to_string()))
}

/// Every other finding names the edges that prove it in `import`.
pub(super) fn route_hidden(
    config: &NoMistakesConfig,
    rule: &crate::config::v2::schema::RuleDef,
    findings: Vec<RuleFinding>,
) -> anyhow::Result<AnalysisDiagnostics> {
    let policy = config.effective_rule_analysis(rule)?.unanalyzable;
    let hidden = |finding: &RuleFinding| finding.import.is_none();
    Ok(route_application(policy, None, findings, hidden))
}
