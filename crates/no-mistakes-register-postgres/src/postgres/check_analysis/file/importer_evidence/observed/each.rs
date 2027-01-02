//! A Vitest table can be shared with SQL lookups when no callback receives
//! a binding for the row or the list. A filtered copy still shares its rows.
use super::direct_call;
use no_mistakes_core::ast::js_literal;
use oxc_ast::ast::{Argument, BinaryOperator, BindingPattern, Expression, Statement};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

pub(in super::super) fn only_each(semantic: &Semantic<'_>, list: SymbolId) -> bool {
    semantic
        .scoping()
        .get_resolved_references(list)
        .filter(|r| !r.is_type())
        .all(|r| table(semantic, r.node_id()))
}

fn table(semantic: &Semantic<'_>, reference: NodeId) -> bool {
    let nodes = semantic.nodes();
    let argument = if let AstKind::StaticMemberExpression(member) = nodes.parent_kind(reference) {
        let filter = nodes.parent_id(reference);
        let AstKind::CallExpression(call) = nodes.parent_kind(filter) else {
            return false;
        };
        if member.optional
            || member.property.name != "filter"
            || call.optional
            || call.callee.span() != member.span
            || !comparison(semantic, &call.arguments)
        {
            return false;
        }
        nodes.parent_id(filter)
    } else {
        reference
    };
    let each = nodes.parent_id(argument);
    let AstKind::CallExpression(call) = nodes.kind(each) else {
        return false;
    };
    let Expression::StaticMemberExpression(method) = &call.callee else {
        return false;
    };
    let Expression::Identifier(receiver) = &method.object else {
        return false;
    };
    let AstKind::CallExpression(register) = nodes.parent_kind(each) else {
        return false;
    };
    let [Argument::StringLiteral(_), Argument::ArrowFunctionExpression(callback)] =
        register.arguments.as_slice()
    else {
        return false;
    };
    let [param] = callback.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::ObjectPattern(fields) = &param.pattern else {
        return false;
    };
    !call.optional
        && !method.optional
        && method.property.name == "each"
        && matches!(call.arguments.as_slice(), [arg] if arg.span() == nodes.kind(argument).span())
        && !register.optional
        && register.callee.span() == call.span
        && callback.params.rest.is_none()
        && param.initializer.is_none()
        && fields.rest.is_none()
        && fields.properties.iter().all(|field| {
            !field.key.is_computed() && matches!(field.value, BindingPattern::BindingIdentifier(_))
        })
        && semantic
            .scoping()
            .get_reference(receiver.reference_id())
            .symbol_id()
            .is_some_and(|id| runner(semantic, id))
}

// A direct primitive comparison cannot mutate the row or capture the array
// supplied as the third filter argument.
fn comparison(semantic: &Semantic<'_>, args: &[Argument<'_>]) -> bool {
    let [Argument::ArrowFunctionExpression(predicate)] = args else {
        return false;
    };
    let [param] = predicate.params.items.as_slice() else {
        return false;
    };
    let BindingPattern::BindingIdentifier(binding) = &param.pattern else {
        return false;
    };
    let Some(Expression::BinaryExpression(test)) = predicate.body.as_expression() else {
        return false;
    };
    let Expression::StaticMemberExpression(field) = &test.left else {
        return false;
    };
    let Expression::Identifier(row) = &field.object else {
        return false;
    };
    !predicate.r#async
        && predicate.params.rest.is_none()
        && param.initializer.is_none()
        && !field.optional
        && matches!(test.right, Expression::StringLiteral(_))
        && matches!(
            test.operator,
            BinaryOperator::StrictEquality | BinaryOperator::StrictInequality
        )
        && binding.symbol_id.get().is_some_and(|symbol| {
            semantic
                .scoping()
                .get_reference(row.reference_id())
                .symbol_id()
                == Some(symbol)
        })
}

fn runner(semantic: &Semantic<'_>, id: SymbolId) -> bool {
    let scope = semantic.scoping();
    let nodes = semantic.nodes();
    let declaration = scope.symbol_declaration(id);
    let AstKind::ImportSpecifier(spec) = nodes.kind(declaration) else {
        return false;
    };
    let AstKind::ImportDeclaration(import) = nodes.parent_kind(declaration) else {
        return false;
    };
    if spec.import_kind.is_type()
        || !matches!(spec.imported.name().as_str(), "describe" | "it" | "test")
        || import.import_kind.is_type()
        || js_literal(&import.source) != "vitest"
    {
        return false;
    }
    // Another import of the same runner could replace its each method.
    let AstKind::Program(program) = nodes.parent_kind(nodes.parent_id(declaration)) else {
        return false;
    };
    program.body.iter().all(|stmt| {
        let Statement::ImportDeclaration(other) = stmt else {
            return true;
        };
        other.import_kind.is_type()
            || js_literal(&other.source) != "vitest"
            || other.specifiers.iter().flatten().all(|item| {
                matches!(item, oxc_ast::ast::ImportDeclarationSpecifier::ImportSpecifier(named)
                    if named.import_kind.is_type() || named.span == spec.span
                    || named.imported.name() != spec.imported.name())
            })
    }) && scope
        .get_resolved_references(id)
        .all(|r| r.is_type() || direct_call(semantic, r.node_id()))
}
