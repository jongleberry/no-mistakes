//! Imports that become rows of a local list of records. An imported object may
//! hold other objects, so the list is read more strictly than a literal one:
//! through `.find` only, and every field only pasted or compared.

use super::{only_evaluated, parent, references};
use oxc_ast::ast::{BindingPattern, UnaryOperator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

/// Whether the array at `node` is a top-level list, not exported, whose own
/// uses cannot write a row or hand out anything a row holds. `let` passes too:
/// reassigning the list is one of those uses, and is refused.
pub(super) fn listed(semantic: &Semantic<'_>, mut node: NodeId) -> bool {
    loop {
        node = semantic.nodes().parent_id(node);
        match semantic.nodes().kind(node) {
            AstKind::TSAsExpression(cast) if cast.type_annotation.is_const_type_reference() => {}
            AstKind::VariableDeclarator(declarator) => {
                let declaration = semantic.nodes().parent_id(node);
                return matches!(
                    semantic.nodes().parent_kind(declaration),
                    AstKind::Program(_)
                ) && symbol(&declarator.id).is_some_and(|list| {
                    references(semantic, list).all(|node| found(semantic, node))
                });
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

fn symbol(pattern: &BindingPattern<'_>) -> Option<SymbolId> {
    match pattern {
        BindingPattern::BindingIdentifier(id) => id.symbol_id.get(),
        _ => None,
    }
}

/// `list.find((row) => ..)` bound to a name, both reading rows only. The name
/// may be a `let`: reassigning it is not a read, and is refused.
fn found(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let (member, AstKind::StaticMemberExpression(find)) = parent(semantic, node) else {
        return false;
    };
    let (call, AstKind::CallExpression(invoked)) = parent(semantic, member) else {
        return false;
    };
    let Some(callback) = invoked
        .arguments
        .first()
        .and_then(|argument| argument.as_expression())
    else {
        return false;
    };
    let (row, AstKind::VariableDeclarator(declarator)) = parent(semantic, call) else {
        return false;
    };
    let exported = matches!(
        semantic
            .nodes()
            .parent_kind(semantic.nodes().parent_id(row)),
        AstKind::ExportDeclaration(_)
    );
    let oxc_ast::ast::Expression::ArrowFunctionExpression(arrow) = callback else {
        return false;
    };
    let [parameter] = arrow.params.items.as_slice() else {
        return false;
    };
    let read = |symbol: Option<SymbolId>| {
        symbol.is_some_and(|row| references(semantic, row).all(|node| reads(semantic, node)))
    };
    find.property.name == "find"
        && invoked.arguments.len() == 1
        && !exported
        && declarator.init.is_some()
        && read(symbol(&parameter.pattern))
        && read(symbol(&declarator.id))
}

/// `!row`, `if (row)`, or a field that is pasted or compared.
fn reads(semantic: &Semantic<'_>, node: NodeId) -> bool {
    let span = semantic.nodes().kind(node).span();
    match parent(semantic, node) {
        (_, AstKind::UnaryExpression(unary)) => unary.operator == UnaryOperator::LogicalNot,
        (_, AstKind::IfStatement(branch)) => branch.test.span() == span,
        (field, AstKind::StaticMemberExpression(_)) => match parent(semantic, field) {
            (template, AstKind::TemplateLiteral(_)) => !matches!(
                semantic.nodes().parent_kind(template),
                AstKind::TaggedTemplateExpression(_)
            ),
            (_, AstKind::BinaryExpression(binary)) => binary.operator.is_equality(),
            _ => false,
        },
        _ => false,
    }
}
