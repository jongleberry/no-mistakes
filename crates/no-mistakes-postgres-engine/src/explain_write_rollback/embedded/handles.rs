//! Candidate transaction handles: bindings of an awaited call result.
use super::handle_uses::Uses;
use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, Program, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic, SemanticBuilder};
use std::collections::BTreeSet;

pub(super) struct Handle {
    /// Span of the call whose awaited result is bound. A call chained on it
    /// starts at the same byte, so the start alone does not name it.
    pub(super) factory_span: (u32, u32),
    /// Some use can commit or hand the handle to code that is not analyzed.
    pub(super) escaped: bool,
    /// Properties of the handle that SQL was run through.
    pub(super) client_properties: BTreeSet<String>,
}

#[derive(Default)]
pub(super) struct Handles {
    /// Keyed by the start of the handle's binding identifier.
    pub(super) by_binding: FxHashMap<u32, Handle>,
    /// Alias binding start to handle binding start.
    pub(super) aliases: FxHashMap<u32, u32>,
}

fn awaited_call_span(declarator: &VariableDeclarator<'_>) -> Option<(u32, u32)> {
    let Expression::AwaitExpression(wait) = unwrap_ts_wrappers(declarator.init.as_ref()?) else {
        return None;
    };
    let Expression::CallExpression(call) = unwrap_ts_wrappers(&wait.argument) else {
        return None;
    };
    (!call.optional).then_some((call.span.start, call.span.end))
}

fn exported(semantic: &Semantic<'_>, declarator: NodeId) -> bool {
    let nodes = semantic.nodes();
    let declaration = nodes.parent_id(declarator);
    matches!(
        nodes.parent_kind(declaration),
        AstKind::ExportDeclaration(_)
    )
}

pub(super) fn collect(program: &Program<'_>) -> Handles {
    let semantic = SemanticBuilder::new()
        .with_build_nodes(true)
        .build(program)
        .semantic;
    let mut handles = Handles::default();
    for node in semantic.nodes().iter() {
        let AstKind::VariableDeclarator(declarator) = node.kind() else {
            continue;
        };
        let BindingPattern::BindingIdentifier(binding) = &declarator.id else {
            continue;
        };
        let (Some(factory_span), Some(symbol)) =
            (awaited_call_span(declarator), binding.symbol_id.get())
        else {
            continue;
        };
        if matches!(
            semantic.nodes().parent_kind(node.id()),
            AstKind::VariableDeclaration(declaration) if declaration.kind.is_var()
        ) {
            continue;
        }
        let mut uses = Uses::new(&semantic, node.id());
        let mut local = !exported(&semantic, node.id()) && uses.stays_local(symbol, false);
        for (start, alias) in std::mem::take(&mut uses.aliases) {
            local &= uses.stays_local(alias, true);
            handles.aliases.insert(start, binding.span.start);
        }
        handles.by_binding.insert(
            binding.span.start,
            Handle {
                factory_span,
                escaped: !local,
                client_properties: uses.client_properties,
            },
        );
    }
    handles
}
