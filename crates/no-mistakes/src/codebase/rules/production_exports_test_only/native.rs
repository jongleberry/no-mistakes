pub(super) mod csharp;
pub(super) mod rust;
pub(super) mod swift;

use super::{config::Selection, uncertain, AnalysisDiagnostics, RuleDef, RuleFinding, RULE_ID};
use crate::codebase::analysis_session::AnalysisSession;
use crate::codebase::rules::path_filter::RulePathFilter;
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use crate::config::v2::{NoMistakesConfig, Unanalyzable};
use anyhow::Result;
use std::path::{Path, PathBuf};

pub(super) struct NativeCheckInput<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) application: &'a RuleDef,
    pub(super) options: &'a Selection,
    pub(super) filter: &'a RulePathFilter,
    pub(super) policy: Unanalyzable,
    pub(super) files: &'a [PathBuf],
    pub(super) session: Option<&'a AnalysisSession>,
}

pub(super) struct NativeContext<'a> {
    pub(super) root: &'a Path,
    pub(super) config: &'a NoMistakesConfig,
    pub(super) application: &'a RuleDef,
    pub(super) options: &'a Selection,
    pub(super) filter: &'a RulePathFilter,
    pub(super) policy: Unanalyzable,
    pub(super) files: &'a [PathBuf],
    pub(super) sources: &'a SourceStore,
}

pub(super) fn check(input: NativeCheckInput<'_>) -> Result<AnalysisDiagnostics> {
    let mut has_rust = false;
    let mut has_csharp = false;
    let mut has_swift = false;
    for file in input.files {
        if !input.options.production(file) || !input.filter.is_match(file) {
            continue;
        }
        match file.extension().and_then(|ext| ext.to_str()) {
            Some("rs") => has_rust = true,
            Some("cs") => has_csharp = true,
            Some("swift") => has_swift = true,
            _ => {}
        }
    }
    if !has_rust && !has_csharp && !has_swift {
        return Ok(AnalysisDiagnostics::default());
    }
    let sources = input
        .session
        .and_then(|s| s.existing_sources_for(input.root))
        .unwrap_or_else(|| {
            crate::codebase::rules::source_access::source_store_for_files(input.files)
        });
    let ctx = NativeContext {
        root: input.root,
        config: input.config,
        application: input.application,
        options: input.options,
        filter: input.filter,
        policy: input.policy,
        files: input.files,
        sources: &sources,
    };
    let mut diagnostics = AnalysisDiagnostics::default();
    if has_rust {
        diagnostics.append(rust::check(&ctx)?);
    }
    if has_csharp {
        diagnostics.append(csharp::check(&ctx)?);
    }
    if has_swift {
        diagnostics.append(swift::check(&ctx)?);
    }
    Ok(diagnostics)
}

pub(super) fn native_finding(
    ctx: &NativeContext<'_>,
    file: &Path,
    line: usize,
    name: &str,
) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: relative_slash_path(ctx.root, file),
        line: line.max(1),
        message: ctx.application.message.as_ref().map_or_else(
            || {
                format!(
                    "production export `{name}` is imported only by configured tests or test helpers; move it into a configured test-helper root or remove its export. Production APIs should serve production code"
                )
            },
            |message| format!("{message}: `{name}`"),
        ),
        import: None,
        target: Some(name.to_owned()),
    }
}

pub(super) fn native_uncertain(
    ctx: &NativeContext<'_>,
    file: &Path,
    line: usize,
    reason: &str,
) -> RuleFinding {
    uncertain(ctx.root, ctx.application, file, line, reason)
}

pub(super) fn append_native_report(
    ctx: &NativeContext<'_>,
    diagnostics: &mut AnalysisDiagnostics,
    unanalyzable: Vec<(PathBuf, usize, String)>,
    findings: Vec<(PathBuf, usize, String)>,
) {
    for (file, line, reason) in unanalyzable {
        diagnostics.unanalyzable(ctx.policy, native_uncertain(ctx, &file, line, &reason));
    }
    for (file, line, name) in findings {
        diagnostics
            .findings
            .push(native_finding(ctx, &file, line, &name));
    }
}

pub(super) fn first_tree_error_line(root: tree_sitter::Node<'_>) -> usize {
    let mut stack = vec![root];
    while let Some(node) = stack.pop() {
        if node.is_error() || node.is_missing() {
            return node.start_position().row + 1;
        }
        let mut cursor = node.walk();
        for child in node.children(&mut cursor) {
            if child.has_error() {
                stack.push(child);
            }
        }
    }
    1
}
