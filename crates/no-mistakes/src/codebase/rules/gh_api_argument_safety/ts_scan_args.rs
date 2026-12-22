//! Argument checking and finding emission helpers for `gh_api_argument_safety::ts_scan`.

use super::argv::{self, ArgToken, ArgvFindings};
use super::options::{CompiledOptions, CompiledWrapper};
use super::summary::extract::unwrap_expr;
use super::summary::WrapperSpec;
use super::ts_scan_consts::{self, ConstFacts};
use super::RULE_ID;
use crate::codebase::dependencies::graph::{DepGraph, ResolvedCallCandidateRef};
use crate::codebase::rules::no_single_enqueue_in_loop::modules::{
    matches_resolved_candidate, ResolvedModules,
};
use no_mistakes_rule_kernel::file_diagnostics::{AnalysisDiagnostics, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;
use oxc_ast::ast::{ArrayExpression, CallExpression, Expression};
use std::path::Path;

pub(super) struct TsScanCtx<'a> {
    pub(super) root: &'a Path,
    pub(super) sources: &'a crate::codebase::ts_source::SourceStore,
    pub(super) graph: &'a DepGraph,
    pub(super) resolved_modules: &'a ResolvedModules,
    pub(super) options: &'a CompiledOptions,
    pub(super) rule_message: Option<&'a str>,
    pub(super) policy: Unanalyzable,
}

pub(super) fn match_configured_wrapper(
    ctx: &TsScanCtx<'_>,
    file: &Path,
    call: &CallExpression<'_>,
) -> Option<(WrapperSpec, bool)> {
    if ctx.options.wrappers.is_empty() {
        return None;
    }
    let sites = ctx.graph.call_sites_in_file(file);
    let start = sites.partition_point(|site| site.offset < call.span.start);
    for site in sites[start..].iter().take_while(|site| site.offset == call.span.start) {
        for candidate in site.targets() {
            for wrapper in &ctx.options.wrappers {
                if matches_wrapper(ctx, wrapper, candidate) {
                    return Some((
                        WrapperSpec {
                            program_index: wrapper.program_index,
                            argv_index: wrapper.argv_index,
                            includes_api: wrapper.includes_api,
                        },
                        site.has_unknown_target(),
                    ));
                }
            }
        }
    }
    None
}

fn matches_wrapper(
    ctx: &TsScanCtx<'_>,
    wrapper: &CompiledWrapper,
    candidate: ResolvedCallCandidateRef<'_>,
) -> bool {
    ctx.graph
        .candidate_matches_module_export(&wrapper.module, &wrapper.export, candidate)
        || ctx
            .resolved_modules
            .files(&wrapper.module)
            .is_some_and(|files| matches_resolved_candidate(files, &wrapper.export, candidate.target))
}

pub(super) struct CallArgsCheck<'a> {
    pub(super) rel: &'a str,
    pub(super) source: &'a str,
    pub(super) consts: &'a ConstFacts,
    pub(super) call: &'a CallExpression<'a>,
    pub(super) spec: WrapperSpec,
    pub(super) arg_offset: usize,
    pub(super) apply_arr: Option<&'a ArrayExpression<'a>>,
}

pub(super) fn check_args(ctx: &TsScanCtx<'_>, site: CallArgsCheck<'_>, diagnostics: &mut AnalysisDiagnostics) {
    let CallArgsCheck { rel, source, consts, call, spec, arg_offset, apply_arr } = site;
    let get_arg = |idx: usize| -> Option<&Expression<'_>> {
        match apply_arr {
            Some(arr) => arr.elements.get(idx)?.as_expression(),
            None => call.arguments.get(arg_offset + idx)?.as_expression(),
        }
    };
    if let Some(prog_idx) = spec.program_index {
        let Some(prog_expr) = get_arg(prog_idx) else { return };
        let prog = ts_scan_consts::expr_to_token(prog_expr, &consts.strings);
        if !matches!(prog, ArgToken::Static(ref s) if s == "gh") {
            return;
        }
    }
    let line = line_at(source, call.span.start);
    let Some(argv_expr) = get_arg(spec.argv_index) else {
        if !spec.includes_api {
            emit_unanalyzable(ctx, rel, line, "gh api wrapper call is missing its argument array", diagnostics);
        }
        return;
    };
    match unwrap_expr(argv_expr) {
        Expression::ArrayExpression(arr) => {
            let tokens = ts_scan_consts::extract_array_tokens(arr, consts);
            emit_argv_findings(ctx, rel, line, argv::inspect_argv(&tokens, spec.includes_api), diagnostics);
        }
        Expression::Identifier(id) => {
            if let Some(known) = consts.arrays.get(id.name.as_str()) {
                if known.mutated {
                    let starts_api = !spec.includes_api
                        || matches!(known.tokens.first(), Some(ArgToken::Static(s)) if s == "api");
                    if starts_api {
                        emit_unanalyzable(ctx, rel, line, "mutated `gh api` argument array cannot be checked statically", diagnostics);
                    }
                    return;
                }
                emit_argv_findings(ctx, rel, line, argv::inspect_argv(&known.tokens, spec.includes_api), diagnostics);
            } else if !spec.includes_api {
                emit_unanalyzable(ctx, rel, line, "unreadable `gh api` argument array passed to wrapper", diagnostics);
            }
        }
        _ if !spec.includes_api => {
            emit_unanalyzable(ctx, rel, line, "non-literal argument array passed to `gh api` wrapper", diagnostics);
        }
        _ => {}
    }
}

fn emit_argv_findings(
    ctx: &TsScanCtx<'_>,
    rel: &str,
    line: usize,
    out: ArgvFindings,
    diagnostics: &mut AnalysisDiagnostics,
) {
    if !out.is_gh_api {
        return;
    }
    if out.endpoint_query {
        let msg = ctx
            .options
            .endpoint_message
            .as_deref()
            .or(ctx.rule_message)
            .unwrap_or("Use structured -f/-F fields instead of an endpoint query string.");
        diagnostics
            .findings
            .push(finding(rel, line, "endpointQuery", format!("{rel}:{line}: {msg}")));
    }
    if out.missing_method {
        let msg = ctx
            .options
            .method_message
            .as_deref()
            .or(ctx.rule_message)
            .unwrap_or("Set an explicit -X/--method when gh api uses field flags (for example -X GET).");
        diagnostics
            .findings
            .push(finding(rel, line, "missingMethod", format!("{rel}:{line}: {msg}")));
    }
    if let Some(reason) = out.unanalyzable {
        emit_unanalyzable(ctx, rel, line, reason, diagnostics);
    }
}

pub(super) fn emit_unanalyzable(
    ctx: &TsScanCtx<'_>,
    rel: &str,
    line: usize,
    detail: &str,
    diagnostics: &mut AnalysisDiagnostics,
) {
    diagnostics.unanalyzable(
        ctx.policy,
        finding(
            rel,
            line,
            "unanalyzable",
            format!("{rel}:{line}: cannot verify gh api arguments ({detail})."),
        ),
    );
}

fn line_at(source: &str, offset: u32) -> usize {
    let end = (offset as usize).min(source.len());
    source[..end].bytes().filter(|&b| b == b'\n').count() + 1
}

pub(super) fn finding(file: &str, line: usize, target: &str, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.to_owned(),
        file: file.to_owned(),
        line: line.max(1),
        message,
        import: None,
        target: Some(target.to_owned()),
    }
}
