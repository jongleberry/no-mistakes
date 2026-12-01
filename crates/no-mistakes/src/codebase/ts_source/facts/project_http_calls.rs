use super::TsFactContext;
use crate::fetch::visitor::FetchVisitor;
use oxc_ast::ast::Program;
use oxc_ast_visit::Visit;
use oxc_semantic::Scoping;

pub(super) fn collect(
    program: &Program<'_>,
    source: &str,
    file: &str,
    context: &TsFactContext,
    scoping: Option<&Scoping>,
) -> Vec<(String, String)> {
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
    visitor
        .fetches
        .into_iter()
        .filter(|fetch| {
            !fetch.dynamic
                && !fetch.unsupported
                && fetch.path.starts_with('/')
                && !fetch.path.starts_with("//")
        })
        .map(|fetch| (fetch.method.to_ascii_uppercase(), fetch.path))
        .collect()
}
