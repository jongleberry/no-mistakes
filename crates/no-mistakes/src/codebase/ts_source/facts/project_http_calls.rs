use super::TsFactContext;
use crate::fetch::types::{SkippedHttpHelperCall, SkippedHttpHelperReason};
use crate::fetch::visitor::FetchVisitor;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;

#[derive(Debug, Clone)]
pub(crate) enum ProjectHttpCall {
    /// `owner` names the only top-level function the call can run in: the
    /// outermost enclosing function when nothing else in the module references
    /// it. `None` means the call may run whenever the module is evaluated.
    Route {
        method: String,
        path: String,
        owner: Option<String>,
    },
    Skipped(SkippedHttpHelperCall),
}

pub(super) fn collect(
    program: &Program<'_>,
    source: &str,
    file: &str,
    context: &TsFactContext,
    scoping: Option<&Scoping>,
    configured: bool,
    unreadable_requests: Vec<u32>,
) -> Vec<ProjectHttpCall> {
    let mut calls = if configured {
        configured_calls(program, source, file, context, scoping)
    } else {
        Vec::new()
    };
    calls.extend(unreadable_requests.into_iter().map(|line| {
        ProjectHttpCall::Skipped(SkippedHttpHelperCall {
            line: line as usize,
            reason: SkippedHttpHelperReason::PlaywrightRequest,
        })
    }));
    calls
}

fn configured_calls(
    program: &Program<'_>,
    source: &str,
    file: &str,
    context: &TsFactContext,
    scoping: Option<&Scoping>,
) -> Vec<ProjectHttpCall> {
    let mut visitor = FetchVisitor::new(source, file, false, false);
    visitor.helpers_only = true;
    let helpers = &context.http_client_helpers;
    // Build scoping at most once so the owner check can read symbol references.
    let built;
    let scoping = match scoping {
        Some(scoping) => scoping,
        None if crate::fetch::helpers::imports_helper_module(program, helpers) => {
            built = oxc_semantic::SemanticBuilder::new().build(program);
            built.semantic.scoping()
        }
        None => return Vec::new(),
    };
    visitor.configure_helpers_with_scoping(program, helpers, scoping);
    if !visitor.has_helper_references() {
        return Vec::new();
    }
    visitor.visit_program(program);
    crate::diagnostics::record_ast_walk();
    let owners = std::mem::take(&mut visitor.fetch_outer_functions);
    let fetched = visitor
        .fetches
        .into_iter()
        .zip(owners)
        .map(|(fetch, owner)| {
            if fetch.path.starts_with('/') && !fetch.path.starts_with("//") {
                let owner = owner.and_then(|(name, symbol)| {
                    // Only a module-scope binding can be the exported function;
                    // a namespace member of the same name is a different binding.
                    (scoping.symbol_scope_id(symbol) == scoping.root_scope_id()
                        && scoping.get_resolved_reference_ids(symbol).is_empty())
                    .then_some(name)
                });
                ProjectHttpCall::Route {
                    method: fetch.method,
                    path: fetch.path,
                    owner,
                }
            } else {
                ProjectHttpCall::Skipped(SkippedHttpHelperCall {
                    line: fetch.line,
                    reason: SkippedHttpHelperReason::NonRootRelativeUrl,
                })
            }
        });
    fetched
        .chain(
            visitor
                .skipped_helpers
                .into_iter()
                .map(ProjectHttpCall::Skipped),
        )
        .collect()
}
