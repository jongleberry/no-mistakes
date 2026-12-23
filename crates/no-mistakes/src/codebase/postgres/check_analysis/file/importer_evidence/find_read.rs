//! Checks whether `const row = LIST.find(...)` or `const row = list[key]` only
//! reads fields from `row` (or tests it), so it cannot hand out a mutable row
//! alias.

use super::{only_evaluated, only_reads_symbol, parent, reads_field, references};
use oxc_ast::ast::{BindingPattern, Expression, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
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

/// Whether the list the `.filter` at `member` returns is bound to a local
/// `const` whose own uses cannot write a row.
pub(super) fn safe_filtered_binding(semantic: &Semantic<'_>, member: NodeId) -> bool {
    let (call, AstKind::CallExpression(_)) = parent(semantic, member) else {
        return false;
    };
    row_symbol(semantic, call).is_some_and(|symbol| only_reads_symbol(semantic, symbol, false))
}

/// Whether the value at `node` is bound to a local `const` whose uses only
/// read fields.
pub(super) fn safe_row_binding(semantic: &Semantic<'_>, node: NodeId) -> bool {
    row_symbol(semantic, node).is_some_and(|symbol| {
        references(semantic, symbol).all(|ref_node| is_safe_row_use(semantic, ref_node))
    })
}

/// Whether the string at `node` is bound to a local `const` that is only
/// tested or pasted into a template, never called or written through.
pub(super) fn safe_string_binding(semantic: &Semantic<'_>, node: NodeId) -> bool {
    row_symbol(semantic, node).is_some_and(|symbol| {
        references(semantic, symbol).all(|ref_node| {
            is_tested(semantic, ref_node)
                || matches!(parent(semantic, ref_node), (id, AstKind::TemplateLiteral(_))
                    if !matches!(semantic.nodes().parent_kind(id), AstKind::TaggedTemplateExpression(_)))
        })
    })
}

/// `!value`, `if (value)` and equality comparisons, loose or strict.
fn is_tested(semantic: &Semantic<'_>, node: NodeId) -> bool {
    match parent(semantic, node).1 {
        AstKind::UnaryExpression(unary) => unary.operator == UnaryOperator::LogicalNot,
        AstKind::IfStatement(branch) => branch.test.span() == semantic.nodes().kind(node).span(),
        AstKind::BinaryExpression(binary) => binary.operator.is_equality(),
        _ => false,
    }
}

fn row_symbol(semantic: &Semantic<'_>, node: NodeId) -> Option<SymbolId> {
    let (decl_id, AstKind::VariableDeclarator(decl)) = parent(semantic, node) else {
        return None;
    };
    if !is_non_exported_const(semantic, decl_id) {
        return None;
    }
    let BindingPattern::BindingIdentifier(row) = &decl.id else {
        return None;
    };
    let symbol = row.symbol_id.get()?;
    let init = decl.init.as_ref()?;
    if unwrap_transparent(init).span() != semantic.nodes().kind(node).span() {
        return None;
    }
    Some(symbol)
}

fn is_safe_row_use(semantic: &Semantic<'_>, ref_node: NodeId) -> bool {
    if reads_field(semantic, ref_node) || is_tested(semantic, ref_node) {
        return true;
    }
    let (parent_id, kind) = parent(semantic, ref_node);
    match kind {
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
