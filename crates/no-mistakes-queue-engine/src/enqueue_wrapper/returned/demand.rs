use super::QueueVisitor;
use crate::extract_prefilter::contains_bytes;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBinding;
use oxc_ast::ast::Expression;

// Only the body needs OXC reference counts. An import and its caller already
// have immutable declaration and lexical shadow facts in ObjectBindings.
pub(crate) fn body(source: &str) -> bool {
    let bytes = source.as_bytes();
    memchr::memmem::find_iter(bytes, b"add").any(|at| {
        let suffix = source[at + 3..].trim_start();
        suffix.starts_with(['(', '<', '/']) && source[..at].trim_end().ends_with(['.', '/'])
    }) && (contains_bytes(bytes, b"function")
        || memchr::memmem::find_iter(bytes, b"=>").nth(1).is_some())
}

pub(crate) fn candidate(source: &str) -> bool {
    let bytes = source.as_bytes();
    if !contains_bytes(bytes, b"import") || !bytes.contains(&b'(') {
        return false;
    }
    // A returned call needs either an immediate invocation or an object
    // literal passed directly or through a const. Leave binding proof to OXC.
    let assigned = contains_bytes(bytes, b"const") && bytes.contains(&b'=');
    memchr::memchr3_iter(b')', b'(', b'=', bytes).any(|at| {
        let next = source[at + 1..].trim_start();
        match bytes[at] {
            b')' => next.starts_with(['(', '/']),
            _ => assigned && next.starts_with(['{', '/']),
        }
    })
}

pub(super) fn imported(v: &QueueVisitor<'_>, expr: &Expression<'_>) -> bool {
    if v.scoping.is_some() {
        return crate::extract_job_id::is_imported_callee(v, expr);
    }
    let Expression::Identifier(id) = expr.get_inner_expression() else {
        return false;
    };
    let name = id.name.as_str();
    v.facts.string_imports.contains_key(name)
        && ObjectBinding::in_scope(v.object_bindings.named(name), name, id.span.start).is_none()
        && !v.facts.returned.type_only.contains(name)
}
