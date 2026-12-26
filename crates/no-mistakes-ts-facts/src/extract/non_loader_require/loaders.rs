//! Proven module-loader checks for `require` call targets.
use super::is_require_key;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentOperator, BindingPattern, Expression, ObjectExpression, ObjectPropertyKind,
};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SymbolId};
use oxc_span::GetSpan;

mod flow;
mod imports;
use flow::straight_line_loader;
use imports::is_create_require_call;
pub(super) use imports::ModuleImports;

pub(super) fn is_proven_loader_binding(
    semantic: &Semantic<'_>,
    call_node: NodeId,
    symbol: SymbolId,
    imports: &ModuleImports,
) -> bool {
    let (scoping, nodes) = (semantic.scoping(), semantic.nodes());
    let decl_node = scoping.symbol_declaration(symbol);
    let (has_init, init_is_loader) = match nodes.kind(decl_node) {
        AstKind::VariableDeclarator(decl)
            if matches!(decl.id, BindingPattern::BindingIdentifier(_)) =>
        {
            (
                decl.init.is_some(),
                decl.init
                    .as_ref()
                    .is_some_and(|init| is_create_require_call(semantic, init, imports)),
            )
        }
        _ => (false, false),
    };
    let writes: Vec<(NodeId, bool)> = scoping
        .get_resolved_references(symbol)
        .filter(|r| r.is_write())
        .map(|r| {
            let assign = nodes.parent_id(r.node_id());
            let is_loader = assigned_create_require(semantic, assign, r.node_id(), imports);
            (assign, is_loader)
        })
        .collect();
    if writes.is_empty() {
        return init_is_loader;
    }
    if (!has_init || init_is_loader) && writes.iter().all(|&(_, ok)| ok) {
        return true;
    }
    straight_line_loader(semantic, decl_node, call_node, &writes)
}

pub(super) fn is_proven_loader_member(
    semantic: &Semantic<'_>,
    call_node: NodeId,
    object: &Expression<'_>,
    imports: &ModuleImports,
) -> bool {
    match unwrap_ts_wrappers(object) {
        Expression::ObjectExpression(obj) => obj_has_create_require(semantic, obj, imports),
        Expression::Identifier(ident) => {
            let scoping = semantic.scoping();
            let Some(symbol) = scoping.get_reference(ident.reference_id()).symbol_id() else {
                return ident.name == "module";
            };
            if imports.namespaces.contains(&symbol) {
                return true;
            }
            if scoping.symbol_is_mutated(symbol) {
                return false;
            }
            let decl_node = scoping.symbol_declaration(symbol);
            let var_decl = semantic.nodes().parent_id(decl_node);
            if matches!(
                semantic.nodes().parent_kind(var_decl),
                AstKind::ExportNamedDeclaration(_) | AstKind::ExportDeclaration(_)
            ) {
                return false;
            }
            let init_is_loader = matches!(
                semantic.nodes().kind(decl_node),
                AstKind::VariableDeclarator(decl)
                    if matches!(decl.id, BindingPattern::BindingIdentifier(_))
                        && decl.init.as_ref().is_some_and(|init| matches!(
                            unwrap_ts_wrappers(init),
                            Expression::ObjectExpression(obj)
                                if obj_has_create_require(semantic, obj, imports)
                        ))
            );
            let Some(writes) = collect_member_require_writes(semantic, symbol, imports) else {
                return false;
            };
            if writes.is_empty() {
                return init_is_loader;
            }
            if init_is_loader && writes.iter().all(|&(_, ok)| ok) {
                return true;
            }
            straight_line_loader(semantic, decl_node, call_node, &writes)
        }
        _ => false,
    }
}

fn obj_has_create_require(
    semantic: &Semantic<'_>,
    obj: &ObjectExpression<'_>,
    imports: &ModuleImports,
) -> bool {
    let mut loader = false;
    for prop in &obj.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(_) => loader = false,
            ObjectPropertyKind::ObjectProperty(p) if p.key.is_computed() => loader = false,
            ObjectPropertyKind::ObjectProperty(p) if is_require_key(&p.key) => {
                loader = is_create_require_call(semantic, &p.value, imports);
            }
            ObjectPropertyKind::MethodProperty(m)
                if m.key.is_computed() || is_require_key(&m.key) =>
            {
                loader = false;
            }
            _ => {}
        }
    }
    loader
}

fn assigned_create_require(
    semantic: &Semantic<'_>,
    parent: NodeId,
    target: NodeId,
    imports: &ModuleImports,
) -> bool {
    let nodes = semantic.nodes();
    matches!(
        nodes.kind(parent),
        AstKind::AssignmentExpression(a)
            if a.operator == AssignmentOperator::Assign
                && a.left.span() == nodes.kind(target).span()
                && is_create_require_call(semantic, &a.right, imports)
    )
}

fn collect_member_require_writes(
    semantic: &Semantic<'_>,
    symbol: SymbolId,
    imports: &ModuleImports,
) -> Option<Vec<(NodeId, bool)>> {
    let nodes = semantic.nodes();
    let mut writes = Vec::new();
    for r in semantic.scoping().get_resolved_references(symbol) {
        let parent = nodes.parent_id(r.node_id());
        let AstKind::StaticMemberExpression(m) = nodes.kind(parent) else {
            return None;
        };
        if m.optional || m.property.name != "require" {
            return None;
        }
        let parent_span = m.span;
        let grand = nodes.parent_id(parent);
        match nodes.kind(grand) {
            AstKind::CallExpression(call) if !call.optional && call.callee.span() == parent_span => {}
            AstKind::AssignmentExpression(a) if a.left.span() == parent_span => {
                writes.push((grand, assigned_create_require(semantic, grand, parent, imports)));
            }
            _ => return None,
        }
    }
    Some(writes)
}
