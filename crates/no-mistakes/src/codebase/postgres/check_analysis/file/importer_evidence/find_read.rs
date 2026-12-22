//! Checks whether `const row = LIST.find(...)` only reads fields from `row`
//! (or checks `!row`), so the call cannot hand out a mutable row alias.

use super::{only_evaluated, parent, reads_field, references};
use oxc_ast::ast::{BindingPattern, Expression, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;

fn is_non_exported_const(semantic: &Semantic<'_>, decl_id: NodeId) -> bool {
    let AstKind::VariableDeclaration(var_decl) = semantic.nodes().parent_kind(decl_id) else {
        return false;
    };
    let var_id = semantic.nodes().parent_id(decl_id);
    var_decl.kind.is_const()
        && !matches!(
            semantic.nodes().parent_kind(var_id),
            AstKind::ExportDeclaration(_) | AstKind::ExportDefaultDeclaration(_)
        )
}

fn unwrap_transparent<'a>(mut expr: &'a Expression<'a>) -> &'a Expression<'a> {
    loop {
        match expr {
            Expression::ParenthesizedExpression(inner) => expr = &inner.expression,
            Expression::TSNonNullExpression(inner) => expr = &inner.expression,
            Expression::TSSatisfiesExpression(inner) => expr = &inner.expression,
            _ => return expr,
        }
    }
}

pub(super) fn safe_found_row_binding(semantic: &Semantic<'_>, member: NodeId) -> bool {
    let (call, AstKind::CallExpression(_)) = parent(semantic, member) else {
        return false;
    };
    safe_row_binding(semantic, call)
}

/// Whether the value at `node` is bound to a local `const` whose uses only
/// read fields.
pub(super) fn safe_row_binding(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let (decl_id, AstKind::VariableDeclarator(decl)) = parent(semantic, node) else {
        return false;
    };
    if !is_non_exported_const(semantic, decl_id) {
        return false;
    }
    let BindingPattern::BindingIdentifier(row) = &decl.id else {
        return false;
    };
    let Some(symbol) = row.symbol_id.get() else {
        return false;
    };
    let Some(init) = decl.init.as_ref() else {
        return false;
    };
    if unwrap_transparent(init).span() != semantic.nodes().kind(node).span() {
        return false;
    }
    references(semantic, symbol).all(|ref_node| is_safe_row_use(semantic, ref_node))
}

fn is_safe_row_use(semantic: &Semantic<'_>, ref_node: NodeId) -> bool {
    if reads_field(semantic, ref_node) {
        return true;
    }
    let (parent_id, kind) = parent(semantic, ref_node);
    match kind {
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::LogicalNot,
        AstKind::VariableDeclarator(decl) => safe_destructure(semantic, ref_node, parent_id, decl),
        _ => false,
    }
}

fn safe_destructure(
    semantic: &Semantic<'_>,
    ref_node: NodeId,
    decl_id: NodeId,
    decl: &oxc_ast::ast::VariableDeclarator<'_>,
) -> bool {
    let Some(init) = decl.init.as_ref() else {
        return false;
    };
    if unwrap_transparent(init).span() != semantic.nodes().kind(ref_node).span()
        || !is_non_exported_const(semantic, decl_id)
    {
        return false;
    }
    let BindingPattern::ObjectPattern(pattern) = &decl.id else {
        return false;
    };
    if pattern.rest.is_some() {
        return false;
    }
    pattern.properties.iter().all(|prop| {
        if prop.key.is_computed() {
            return false;
        }
        let BindingPattern::BindingIdentifier(field) = &prop.value else {
            return false;
        };
        field
            .symbol_id
            .get()
            .is_some_and(|symbol| references(semantic, symbol).all(|n| only_evaluated(semantic, n)))
    })
}
