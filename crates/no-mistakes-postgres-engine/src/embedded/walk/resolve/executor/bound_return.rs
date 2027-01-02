use super::ScopeVisitor;
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{Expression, ObjectPropertyKind};

/// Keep this fallback at the executor. A helper may change its arguments even
/// when its own return is fixed, so this is not a summary of builder effects.
pub(super) fn site(visitor: &ScopeVisitor<'_>, argument: &Expression<'_>) -> Option<String> {
    use crate::embedded::helpers::{sentinel, ImportedSite, SiteKind};
    let Expression::CallExpression(call) = unwrap_ts_wrappers(argument) else {
        return None;
    };
    let Expression::Identifier(id) = unwrap_ts_wrappers(&call.callee) else {
        return None;
    };
    if call.optional || !visitor.is_hole_helper(id.name.as_str()) {
        return None;
    }
    // An argument may be unclassified because a prior mutation put SQL
    // into a result row. Preserve the lexical walk's negative evidence.
    let tags = visitor.functions.imported_sql_tags();
    let mut computed = false;
    for argument in &call.arguments {
        let expr = unwrap_ts_wrappers(argument.as_expression()?);
        computed |= computed_input(visitor, expr);
        if crate::embedded::tags::fragments::holds_fragment(
            expr,
            false,
            &mut |name| super::super::compose::tag_shadowed(name, visitor),
            tags,
        ) {
            return None;
        }
        if let Some(read) = crate::embedded::tags::fragments::Read::of(expr) {
            if visitor.fragment_written(&read).is_some()
                || tags.query_data(&read, &visitor.query_results) == Some(false)
            {
                return None;
            }
        }
    }
    if !computed {
        return None;
    }
    let site = ImportedSite {
        local: id.name.to_string(),
        kind: SiteKind::BoundReturn,
        member: None,
        constant: None,
        args: Vec::new(),
        given: Vec::new(),
        value_used: true,
        line: byte_offset_to_line(visitor.source, call.span.start as usize),
    };
    let index = visitor
        .imported_sites
        .borrow_mut()
        .intern(call.span.start, site);
    Some(sentinel::encode(index))
}

/// A failed read of an ordinary name or property may mean it hides a
/// fragment. Only extend the walk for computed data the argument classifier
/// cannot represent. The helper still has to bind every interpolation.
fn computed_input(visitor: &ScopeVisitor<'_>, expr: &Expression<'_>) -> bool {
    match expr {
        Expression::NewExpression(new) => matches!(unwrap_ts_wrappers(&new.callee),
            Expression::Identifier(id) if id.name == "Date"
                && !visitor.functions.imported_sql_tags().locally_bound(id.span.start)
                && visitor.binding("Date").is_none()),
        Expression::ObjectExpression(object) => object.properties.iter().any(|field| {
            matches!(field, ObjectPropertyKind::ObjectProperty(field)
                if matches!(unwrap_ts_wrappers(&field.value), Expression::BinaryExpression(_) | Expression::TemplateLiteral(_)))
        }),
        Expression::LogicalExpression(logical) => matches!(logical.right, Expression::NullLiteral(_)),
        _ => false,
    }
}
