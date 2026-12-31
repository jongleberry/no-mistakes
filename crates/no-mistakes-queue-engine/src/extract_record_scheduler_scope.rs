//! A local template's `name` and `priority` mean what they meant where the template was
//! declared, so a same-named constant inside the scheduling function cannot change them.
use crate::extract_helpers::literal_or_import;
use crate::extract_model::{EnqueuePriority, ProducerSite};
use crate::extract_record::effective_member;
use no_mistakes_ts_analysis::ts_queues::object_bindings::ObjectBindings;
use oxc_ast::ast::{Expression, ObjectExpression};
use std::collections::HashMap;

const MAX_HOPS: u8 = 8;

enum Scoped<'n, 'a> {
    Expr(&'n Expression<'a>),
    Unreadable,
}

/// Follows const aliases from the identifier's own position. An identifier with no binding
/// is an import or a global, so the file-wide tables still answer for it.
fn resolve<'n, 'a>(expr: &'n Expression<'a>, bindings: &ObjectBindings<'a>) -> Scoped<'n, 'a> {
    let mut current = expr.get_inner_expression();
    for _ in 0..=MAX_HOPS {
        let Expression::Identifier(id) = current else {
            return Scoped::Expr(current);
        };
        let Some(binding) = bindings.lookup(id.name.as_str(), id.span.start) else {
            return Scoped::Expr(current);
        };
        match binding.init {
            Some(init) if !bindings.is_mutated(binding.resolve_at) => {
                current = init.get_inner_expression();
            }
            _ => return Scoped::Unreadable,
        }
    }
    Scoped::Unreadable
}

pub(super) fn apply<'a>(
    site: &mut ProducerSite,
    object: &ObjectExpression<'a>,
    bindings: &ObjectBindings<'a>,
    consts: &HashMap<String, String>,
    imports: &HashMap<String, (String, String)>,
    numbers: &HashMap<String, f64>,
) {
    if let Some(name) = effective_member(object, "name") {
        (site.job, site.job_import) = match resolve(name, bindings) {
            Scoped::Expr(name) => literal_or_import(name, consts, imports),
            Scoped::Unreadable => (None, None),
        };
    }
    let priority =
        effective_member(object, "opts").and_then(|opts| match opts.get_inner_expression() {
            Expression::ObjectExpression(opts) => effective_member(opts, "priority"),
            _ => None,
        });
    if let Some(priority) =
        priority.filter(|expr| matches!(expr.get_inner_expression(), Expression::Identifier(_)))
    {
        site.priority = match resolve(priority, bindings) {
            Scoped::Expr(value) => {
                match crate::extract_priority::const_nonnegative_integer(value, numbers) {
                    Some(0.0) => EnqueuePriority::Unprioritized,
                    Some(value) => EnqueuePriority::Prioritized(value),
                    None => EnqueuePriority::Dynamic,
                }
            }
            Scoped::Unreadable => EnqueuePriority::Dynamic,
        };
    }
}
