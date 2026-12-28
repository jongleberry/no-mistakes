use crate::extract_helpers::static_string;
use crate::extract_job_id::{is_imported_callee, referenced_symbol};
use crate::extract_visitor::QueueVisitor;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, VariableDeclarator};

// Match the original declaration-order string lookup, but distinguish
// bindings with the same spelling. A wrapped literal is not a raw string.
pub(crate) fn note_string(visitor: &mut QueueVisitor<'_>, decl: &VariableDeclarator<'_>) {
    let (BindingPattern::BindingIdentifier(id), Some(init)) = (&decl.id, &decl.init) else {
        return;
    };
    let value = match init.get_inner_expression() {
        Expression::Identifier(next) if visitor.binding_is_const => {
            referenced_symbol(visitor, next)
                .and_then(|symbol| visitor.dispatch_strings.get(&symbol).cloned())
        }
        _ => static_string(init),
    };
    if let (Some(symbol), Some(value)) = (id.symbol_id.get(), value) {
        visitor.dispatch_strings.insert(symbol, value);
    }
}

pub(super) fn dispatch_value(
    visitor: &QueueVisitor<'_>,
    expr: &Expression<'_>,
    guard: bool,
) -> (Option<String>, Option<String>) {
    // With a possible fallback, keep only the raw literals and already
    // visited bindings that equality and switch dispatch recognized before.
    if visitor.dispatch_fallback && !guard {
        let job = match expr {
            Expression::Identifier(id) => referenced_symbol(visitor, id)
                .and_then(|symbol| visitor.dispatch_strings.get(&symbol).cloned()),
            _ => static_string(expr),
        };
        return (job, None);
    }
    let value = expr.get_inner_expression();
    let Expression::Identifier(id) = value else {
        return (static_string(value), None);
    };
    if is_imported_callee(visitor, value) {
        let name = id.name.as_str();
        let imported = visitor.facts.string_imports.contains_key(name);
        return (None, imported.then(|| name.to_owned()));
    }
    (local_job(visitor, id, guard), None)
}

fn local_job(
    visitor: &QueueVisitor<'_>,
    id: &IdentifierReference<'_>,
    guard: bool,
) -> Option<String> {
    let mut symbol = referenced_symbol(visitor, id)?;
    // Only const aliases can extend the chain. A terminal let or var may
    // supply an existing finding, but a new guard must have a stable value.
    for _ in 0..=visitor.processor_consts.values.len() {
        if guard && visitor.scoping?.symbol_is_mutated(symbol) {
            return None;
        }
        match visitor.processor_consts.values.get(&symbol) {
            Some(Expression::Identifier(next)) => {
                symbol = referenced_symbol(visitor, next)?;
            }
            Some(value) => return static_string(value),
            None => return visitor.dispatch_strings.get(&symbol).cloned(),
        }
    }
    None
}
