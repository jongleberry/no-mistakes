use super::{Options, RULE_ID};
use no_mistakes_rule_kernel::file_diagnostics::{route_application, AnalysisDiagnostics};
use no_mistakes_rule_kernel::finding::RuleFinding;
use crate::codebase::dependencies::graph::{DepGraph, NodeId};
use crate::codebase::dependencies::{EdgeKind, ModuleGlobMatcher, RelationshipArg};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::config::v2::NoMistakesConfig;
use anyhow::Result;
use globset::{Glob, GlobSet, GlobSetBuilder};
use std::collections::HashSet;
use std::path::Path;

pub(super) fn config_matchers(
    anchor: &ConfigAnchor,
    opts: &Options,
) -> Result<(Option<ModuleGlobMatcher>, Option<GlobSet>), Vec<RuleFinding>> {
    if opts.roots.is_empty()
        || (opts.forbidden_modules.is_empty() && opts.forbidden_files.is_empty())
    {
        let key = if opts.roots.is_empty() {
            "roots"
        } else if opts.forbidden_modules.is_empty() {
            "forbiddenModules"
        } else {
            "forbiddenFiles"
        };
        return Err(vec![config_emit(
            anchor,
            anchor.option_line(key),
            format!(
                "{RULE_ID}: each rule entry requires at least one root and \
                 one forbiddenModules or forbiddenFiles entry"
            ),
        )]);
    }
    let modules = match ModuleGlobMatcher::new_with_node_builtin_aliases(&opts.forbidden_modules) {
        Ok(matcher) => matcher,
        Err(error) => {
            return Err(vec![config_emit(
                anchor,
                anchor.invalid_glob_line("forbiddenModules", &opts.forbidden_modules),
                format!("{RULE_ID}: invalid glob pattern in forbiddenModules: {error}"),
            )]);
        }
    };
    let files = match build_globset(&opts.forbidden_files) {
        Ok(matcher) => matcher,
        Err(error) => {
            return Err(vec![config_emit(
                anchor,
                anchor.invalid_glob_line("forbiddenFiles", &opts.forbidden_files),
                format!("{RULE_ID}: invalid glob pattern in forbiddenFiles: {error}"),
            )]);
        }
    };
    Ok((modules, files))
}

fn config_emit(anchor: &ConfigAnchor, line: usize, message: String) -> RuleFinding {
    anchor.emit(RULE_ID, line, message, None, None)
}

pub(super) fn build_globset(patterns: &[String]) -> Result<Option<GlobSet>> {
    if patterns.is_empty() {
        return Ok(None);
    }
    let mut builder = GlobSetBuilder::new();
    for p in patterns {
        builder.add(Glob::new(p)?);
    }
    Ok(Some(builder.build()?))
}

pub(super) fn edge_kind_str(k: &EdgeKind) -> String {
    k.as_str().to_string()
}

pub(super) fn effective_allowed_edges(
    opts: &Options,
) -> Option<HashSet<EdgeKind>> {
    let mut set = crate::codebase::dependencies::relationship_filter(&opts.relationships)?;
    if !opts.include_type_imports {
        set.remove(&EdgeKind::TypeImport);
        set.remove(&EdgeKind::WorkspaceTypeImport);
    }
    Some(set)
}

pub(super) fn repro_command(
    root_str: &str,
    target_name: &str,
    node: &NodeId,
    relationships: &[RelationshipArg],
) -> String {
    let target_flag = match node {
        NodeId::Module(_) => format!("--target-module '{}'", target_name.replace('\'', "'\\''")),
        _ => format!("--filter '{}'", target_name.replace('\'', "'\\''")),
    };
    let rel_flags = if relationships.is_empty() {
        " --relationship all".to_string()
    } else {
        relationships
            .iter()
            .map(|r| format!(" --relationship {}", r.as_str()))
            .collect::<String>()
    };
    format!(
        "no-mistakes dependencies '{}' {target_flag}{rel_flags} --format json",
        root_str.replace('\'', "'\\''")
    )
}

/// A reached Dart file with a directive that leads nowhere can depend on a
/// forbidden file, but nothing proves it. The target sets these apart.
pub(super) fn hidden_dart_dependencies(
    root: &Path,
    graph: &DepGraph,
    reached: &crate::fx::PathSet,
    allowed: Option<&HashSet<EdgeKind>>,
) -> Vec<RuleFinding> {
    if allowed.is_some_and(|kinds| !kinds.contains(&EdgeKind::DartImport)) {
        return Vec::new();
    }
    let gaps = graph.dart.gaps().iter();
    gaps.filter(|gap| gap.hides_dependency() && reached.contains(&gap.file))
        .map(|gap| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: super::RULE_ID.to_string(),
            file: crate::codebase::ts_source::relative_slash_path(root, &gap.file),
            line: gap.line as usize,
            message: format!(
                "Dart dependency that cannot be checked: {}. Make the directive lead to a file \
                 that is read, or set `options.unanalyzable`.",
                gap.detail
            ),
            import: None,
            target: Some("unanalyzable".to_string()),
        })
        .collect()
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
