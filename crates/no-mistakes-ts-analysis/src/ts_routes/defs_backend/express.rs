use super::{BindingPattern, CallExpression, Expression, Function, Program, Statement};
use oxc_ast::{ast::ClassElement, AstKind};
use oxc_semantic::{Semantic, SemanticBuilder};
use oxc_syntax::node::NodeId;
use std::collections::HashSet;

/// Keep the exact references, so nested bindings never inherit the proof.
pub(super) fn receivers(
    program: &Program<'_>,
    name: &str,
    semantic: Option<&Semantic<'_>>,
) -> HashSet<u32> {
    let mut starts = HashSet::new();
    if !program.body.iter().any(|stmt| matches!(stmt,
        Statement::ImportDeclaration(import) if import.source.value == "express" && !import.import_kind.is_type()
    )) {
        return starts;
    }
    let built;
    let sem = match semantic.filter(|s| !s.nodes().is_empty()) {
        Some(s) => s,
        None => {
            built = SemanticBuilder::new().with_build_nodes(true).build(program);
            &built.semantic
        }
    };
    for node in sem.nodes().iter() {
        let AstKind::CallExpression(call) = node.kind() else {
            continue;
        };
        let Some(target) = installer(sem, call) else {
            continue;
        };
        for (arg, param) in call.arguments.iter().zip(&target.params.items) {
            let Some(expr) = arg.as_expression() else {
                break;
            };
            let BindingPattern::BindingIdentifier(id) = &param.pattern else {
                continue;
            };
            if id.name != name || !is_app(sem, expr) {
                continue;
            }
            if let Some(symbol) = id
                .symbol_id
                .get()
                .filter(|&s| !sem.scoping().symbol_is_mutated(s))
            {
                starts.extend(
                    sem.symbol_references(symbol)
                        .map(|r| sem.reference_span(r).start),
                );
            }
        }
    }
    starts
}

fn declaration(sem: &Semantic<'_>, expr: &Expression<'_>) -> Option<NodeId> {
    let reference = expr.get_identifier_reference()?.reference_id.get()?;
    let scope = sem.scoping();
    let symbol = scope.get_reference(reference).symbol_id()?;
    (!scope.symbol_is_mutated(symbol)).then(|| scope.symbol_declaration(symbol))
}

fn is_app(sem: &Semantic<'_>, expr: &Expression<'_>) -> bool {
    let nodes = sem.nodes();
    let init = if let Some(id) = declaration(sem, expr) {
        let AstKind::VariableDeclarator(var) = nodes.kind(id) else {
            return false;
        };
        if !matches!(var.id, BindingPattern::BindingIdentifier(_))
            || !matches!(nodes.parent_kind(id), AstKind::VariableDeclaration(d) if d.kind.is_const())
        {
            return false;
        }
        var.init.as_ref()
    } else {
        Some(expr)
    };
    let Some(Expression::CallExpression(call)) = init else {
        return false;
    };
    let Some(id) = declaration(sem, &call.callee) else {
        return false;
    };
    matches!(nodes.kind(id), AstKind::ImportDefaultSpecifier(_))
        && matches!(nodes.parent_kind(id), AstKind::ImportDeclaration(i)
            if !i.import_kind.is_type() && i.source.value == "express")
}

fn installer<'a>(sem: &Semantic<'a>, call: &CallExpression<'_>) -> Option<&'a Function<'a>> {
    let nodes = sem.nodes();
    if let Some(id) = declaration(sem, &call.callee) {
        return match nodes.kind(id) {
            AstKind::Function(f) if f.is_declaration() => Some(f),
            _ => None,
        };
    }
    let Expression::StaticMemberExpression(member) = &call.callee else {
        return None;
    };
    if !matches!(member.object, Expression::ThisExpression(_)) {
        return None;
    }
    // A nested ordinary function has its own this. Require a direct method owner.
    let owner = nodes
        .ancestors(call.node_id.get())
        .find(|n| matches!(n.kind(), AstKind::Function(_)))?;
    let AstKind::MethodDefinition(method) = nodes.parent_kind(owner.id()) else {
        return None;
    };
    let AstKind::ClassBody(body) = nodes.parent_kind(method.node_id.get()) else {
        return None;
    };
    body.body.iter().find_map(|element| {
        let ClassElement::MethodDefinition(candidate) = element else {
            return None;
        };
        (candidate.r#static == method.r#static
            && candidate.kind == oxc_ast::ast::MethodDefinitionKind::Method
            && matches!(&candidate.key, oxc_ast::ast::PropertyKey::StaticIdentifier(key) if key.name == member.property.name))
        .then_some(&*candidate.value)
    })
}
