//! Match a JSX parameter to direct calls of its own helper. Each argument is
//! resolved in the caller's scope and each default in the declaration's scope.
use super::super::components::is_component_name;
use oxc_ast::ast::{Argument, CallExpression, Expression, FormalParameters, Program};
use oxc_ast::AstKind;
use oxc_semantic::{Scoping, Semantic, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};
use std::collections::{BTreeSet, HashMap};

pub(super) type Targets = HashMap<Span, BTreeSet<String>>;

pub(super) fn collect(program: &Program<'_>, prepared: Option<&Semantic<'_>>) -> Targets {
    let mut targets = Targets::new();
    if !program.source_type.is_jsx() {
        return targets;
    }
    let owned;
    let semantic = if let Some(semantic) = prepared {
        semantic
    } else {
        owned = SemanticBuilder::new().with_build_nodes(true).build(program);
        &owned.semantic
    };
    for node in semantic.nodes().iter() {
        let (helper, params) = match node.kind() {
            AstKind::Function(f) if !f.is_expression() && !f.generator => {
                let Some(id) = &f.id else { continue };
                (id.symbol_id(), &*f.params)
            }
            AstKind::VariableDeclarator(decl) => {
                let (Some(id), Some(init)) = (decl.id.get_binding_identifier(), &decl.init) else {
                    continue;
                };
                if !semantic
                    .scoping()
                    .symbol_flags(id.symbol_id())
                    .is_const_variable()
                {
                    continue;
                }
                let params = match init.get_inner_expression() {
                    Expression::ArrowFunctionExpression(f) => &*f.params,
                    Expression::FunctionExpression(f) if !f.generator => &*f.params,
                    _ => continue,
                };
                (id.symbol_id(), params)
            }
            _ => continue,
        };
        collect_helper(semantic, helper, params, &mut targets);
    }
    targets
}

fn collect_helper(
    semantic: &Semantic<'_>,
    helper: SymbolId,
    params: &FormalParameters<'_>,
    targets: &mut Targets,
) {
    let scope = semantic.scoping();
    let nodes = semantic.nodes();
    for (index, param) in params.items.iter().enumerate() {
        let Some(id) = param.pattern.get_binding_identifier() else {
            continue;
        };
        if !is_component_name(id.name.as_str()) {
            continue;
        }
        let symbol = id.symbol_id();
        let mut names = BTreeSet::new();
        if !scope.symbol_is_mutated(helper) && !scope.symbol_is_mutated(symbol) {
            for reference in scope.get_resolved_references(helper) {
                let AstKind::CallExpression(call) = nodes.parent_kind(reference.node_id()) else {
                    continue;
                };
                if call.callee.span() != nodes.kind(reference.node_id()).span() {
                    continue;
                }
                if let Some(name) = argument(scope, call, index, param.initializer.as_deref()) {
                    names.insert(name);
                }
            }
        }
        for reference in scope.get_resolved_references(symbol) {
            targets.insert(nodes.kind(reference.node_id()).span(), names.clone());
        }
    }
}

fn argument(
    scope: &Scoping,
    call: &CallExpression<'_>,
    index: usize,
    default: Option<&Expression<'_>>,
) -> Option<String> {
    if call
        .arguments
        .iter()
        .take(index + 1)
        .any(Argument::is_spread)
    {
        return None;
    }
    let value = match call.arguments.get(index) {
        None => default?,
        Some(arg) => {
            let expr = arg.as_expression()?.get_inner_expression();
            if matches!(expr, Expression::Identifier(id) if id.name == "undefined" && scope.get_reference(id.reference_id()).symbol_id().is_none())
            {
                default?
            } else {
                expr
            }
        }
    };
    let Expression::Identifier(id) = value.get_inner_expression() else {
        return None;
    };
    let symbol = scope.get_reference(id.reference_id()).symbol_id()?;
    (scope.get_root_binding(id.name) == Some(symbol) && !scope.symbol_is_mutated(symbol))
        .then(|| id.name.to_string())
}
