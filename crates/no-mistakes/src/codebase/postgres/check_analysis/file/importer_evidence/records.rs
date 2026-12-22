//! Imports that become rows of a local list of records.

use super::{only_evaluated, only_reads_symbol, parent};
use oxc_ast::ast::BindingPattern;
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};

/// Whether the array at `node` is a top-level `const` list, not exported,
/// whose own uses cannot write a row.
pub(super) fn listed(semantic: &Semantic<'_>, mut node: NodeId) -> bool {
    loop {
        node = semantic.nodes().parent_id(node);
        match semantic.nodes().kind(node) {
            AstKind::TSAsExpression(cast) if cast.type_annotation.is_const_type_reference() => {}
            AstKind::VariableDeclarator(declarator) => {
                let BindingPattern::BindingIdentifier(list) = &declarator.id else {
                    return false;
                };
                let declaration = semantic.nodes().parent_id(node);
                return matches!(
                    semantic.nodes().parent_kind(declaration),
                    AstKind::Program(_)
                ) && list
                    .symbol_id
                    .get()
                    .is_some_and(|symbol| only_reads_symbol(semantic, symbol, false));
            }
            _ => return false,
        }
    }
}

/// `{ key: record.field }` as an element of such a list.
pub(super) fn copies_field(semantic: &Semantic<'_>, member: NodeId) -> bool {
    if !only_evaluated(semantic, member) {
        return false;
    }
    let (property, AstKind::ObjectProperty(_)) = parent(semantic, member) else {
        return false;
    };
    let (object, AstKind::ObjectExpression(_)) = parent(semantic, property) else {
        return false;
    };
    let (array, AstKind::ArrayExpression(_)) = parent(semantic, object) else {
        return false;
    };
    listed(semantic, array)
}
