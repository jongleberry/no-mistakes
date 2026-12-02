use super::TsFactContext;
use crate::fetch::types::{SkippedHttpHelperCall, SkippedHttpHelperReason};
use crate::fetch::visitor::FetchVisitor;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;

#[derive(Debug, Clone)]
pub(crate) enum ProjectHttpCall {
    Route { method: String, path: String },
    Skipped(SkippedHttpHelperCall),
}

pub(super) fn collect(
    program: &Program<'_>,
    source: &str,
    file: &str,
    context: &TsFactContext,
    scoping: Option<&Scoping>,
) -> Vec<ProjectHttpCall> {
    let mut visitor = FetchVisitor::new(source, file, false, false);
    visitor.helpers_only = true;
    if let Some(scoping) = scoping {
        visitor.configure_helpers_with_scoping(program, &context.http_client_helpers, scoping);
    } else {
        visitor.configure_helpers(program, &context.http_client_helpers);
    }
    if !visitor.has_helper_references() {
        return Vec::new();
    }
    visitor.visit_program(program);
    crate::diagnostics::record_ast_walk();
    let fetched = visitor.fetches.into_iter().map(|fetch| {
        if fetch.path.starts_with('/') && !fetch.path.starts_with("//") {
            ProjectHttpCall::Route {
                method: fetch.method,
                path: fetch.path,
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
