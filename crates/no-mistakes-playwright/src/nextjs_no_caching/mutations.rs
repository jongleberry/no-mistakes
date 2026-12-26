use oxc_ast::ast::{BindingPattern, CallExpression, Expression, Program};
use oxc_ast::AstKind;
use oxc_semantic::{AstNodes, NodeId, Scoping, SemanticBuilder, SymbolId};
use oxc_span::{GetSpan, Span};
use oxc_syntax::operator::UnaryOperator;
use rustc_hash::FxHashSet;

mod roots;

use roots::RefEdges;

#[derive(Clone, Copy, PartialEq, Eq)]
enum LinkKind {
    Direct,
    Spread,
    Nested,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum UseKind {
    Safe,
    Shallow,
    Deep,
}

#[derive(Default)]
pub(super) struct SemanticFacts {
    pub(super) mutated_objects: FxHashSet<u32>,
    pub(super) bound_undefined_spans: FxHashSet<u32>,
}

/// Collect declaration `span.start` offsets for bindings whose object/array
/// contents may be mutated or escape outside read-only `fetch` option uses,
/// plus reference spans for semantically bound `undefined` identifiers.
pub(super) fn collect_semantic_facts(program: &Program<'_>) -> SemanticFacts {
    let built = SemanticBuilder::new().with_build_nodes(true).build(program);
    let nodes = built.semantic.nodes();
    let scoping = built.semantic.scoping();
    let mut shallow = FxHashSet::default();
    let mut deep = FxHashSet::default();
    let mut bound_undefined_spans = FxHashSet::default();
    let mut edges = RefEdges::default();

    for sym in scoping.symbol_ids() {
        let is_undefined = scoping.symbol_name(sym) == "undefined";
        if is_exported(nodes, scoping.symbol_declaration(sym)) {
            deep.insert(sym);
        }
        for reference in scoping.get_resolved_references(sym) {
            if is_undefined {
                bound_undefined_spans.insert(nodes.kind(reference.node_id()).span().start);
            }
            match classify_use(nodes, scoping, reference.node_id(), sym, &mut edges) {
                UseKind::Safe => {}
                UseKind::Shallow => {
                    shallow.insert(sym);
                }
                UseKind::Deep => {
                    deep.insert(sym);
                }
            }
        }
    }
    SemanticFacts {
        mutated_objects: edges.propagate(scoping, shallow, deep),
        bound_undefined_spans,
    }
}

fn is_exported(nodes: &AstNodes<'_>, decl_id: NodeId) -> bool {
    let AstKind::VariableDeclarator(_) = nodes.kind(decl_id) else {
        return false;
    };
    let parent_id = nodes.parent_id(decl_id);
    matches!(nodes.kind(parent_id), AstKind::VariableDeclaration(_))
        && matches!(
            nodes.parent_kind(parent_id),
            AstKind::ExportDeclaration(_) | AstKind::ExportNamedDeclaration(_)
        )
}

fn unwrap_wrapper_parents(nodes: &AstNodes<'_>, mut cur: NodeId) -> NodeId {
    loop {
        let parent_id = nodes.parent_id(cur);
        if matches!(
            nodes.kind(parent_id),
            AstKind::TSAsExpression(_)
                | AstKind::TSSatisfiesExpression(_)
                | AstKind::TSNonNullExpression(_)
                | AstKind::TSTypeAssertion(_)
                | AstKind::TSInstantiationExpression(_)
                | AstKind::ParenthesizedExpression(_)
        ) {
            cur = parent_id;
        } else {
            return cur;
        }
    }
}

fn classify_use(
    nodes: &AstNodes<'_>,
    scoping: &Scoping,
    start: NodeId,
    sym: SymbolId,
    edges: &mut RefEdges,
) -> UseKind {
    let mut cur = start;
    let mut link = LinkKind::Direct;
    loop {
        cur = unwrap_wrapper_parents(nodes, cur);
        let parent_id = nodes.parent_id(cur);
        let cur_span = nodes.kind(cur).span();
        match nodes.kind(parent_id) {
            AstKind::CallExpression(call) if is_fetch_options_arg(scoping, call, cur_span) => {
                return UseKind::Safe;
            }
            AstKind::SpreadElement(_)
                if matches!(nodes.parent_kind(parent_id), AstKind::ObjectExpression(_)) =>
            {
                link = match link {
                    LinkKind::Direct => LinkKind::Spread,
                    other => other,
                };
                cur = nodes.parent_id(parent_id);
            }
            AstKind::ObjectProperty(prop)
                if prop.value.span() == cur_span
                    && matches!(nodes.parent_kind(parent_id), AstKind::ObjectExpression(_)) =>
            {
                link = LinkKind::Nested;
                cur = nodes.parent_id(parent_id);
            }
            AstKind::VariableDeclarator(decl)
                if decl.init.as_ref().is_some_and(|i| i.span() == cur_span) =>
            {
                let BindingPattern::BindingIdentifier(lhs) = &decl.id else {
                    return UseKind::Deep;
                };
                let Some(lhs_sym) = lhs.symbol_id.get() else {
                    return UseKind::Deep;
                };
                match link {
                    LinkKind::Direct => edges.add_alias(lhs_sym, sym),
                    LinkKind::Spread => edges.add_spread_copy(lhs_sym, sym),
                    LinkKind::Nested => edges.add_nested_ref(lhs_sym, sym),
                }
                return UseKind::Safe;
            }
            AstKind::StaticMemberExpression(m)
                if link == LinkKind::Direct && m.object.span() == cur_span =>
            {
                return if is_shallow_member_write(nodes, parent_id) {
                    UseKind::Shallow
                } else {
                    UseKind::Deep
                };
            }
            AstKind::ComputedMemberExpression(m)
                if link == LinkKind::Direct && m.object.span() == cur_span =>
            {
                return if is_shallow_member_write(nodes, parent_id) {
                    UseKind::Shallow
                } else {
                    UseKind::Deep
                };
            }
            _ => return UseKind::Deep,
        }
    }
}

fn is_fetch_options_arg(scoping: &Scoping, call: &CallExpression<'_>, span: Span) -> bool {
    let Expression::Identifier(id) = &call.callee else {
        return false;
    };
    let is_global = id.name == "fetch"
        && id
            .reference_id
            .get()
            .is_some_and(|ref_id| scoping.get_reference(ref_id).symbol_id().is_none());
    is_global && call.arguments.get(1).is_some_and(|arg| arg.span() == span)
}

fn is_shallow_member_write(nodes: &AstNodes<'_>, member_id: NodeId) -> bool {
    let target_id = unwrap_wrapper_parents(nodes, member_id);
    let target_span = nodes.kind(target_id).span();
    match nodes.parent_kind(target_id) {
        AstKind::AssignmentExpression(a) => a.left.span() == target_span,
        AstKind::UpdateExpression(u) => u.argument.span() == target_span,
        AstKind::UnaryExpression(u) => {
            u.operator == UnaryOperator::Delete && u.argument.span() == target_span
        }
        _ => false,
    }
}
