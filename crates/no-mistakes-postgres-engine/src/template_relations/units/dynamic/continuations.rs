//! A standalone clause protects subsequent appends reached through that statement.
use super::argument;
use crate::template_relations::tags::Bindings;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::{ast, AstKind};
use oxc_semantic::{NodeId, SymbolId};
use std::collections::{HashMap, HashSet};

#[derive(Default)]
pub(super) struct Continuations {
    pub(super) extended: HashSet<u32>,
    collected: HashSet<SymbolId>,
    closed: HashMap<(SymbolId, NodeId), u32>,
}

impl Continuations {
    pub(super) fn record<'a>(
        &mut self,
        bindings: &Bindings<'_, 'a>,
        receiver: &'a ast::Expression<'a>,
        links: &[&'a ast::CallExpression<'a>],
    ) -> Option<&'a ast::TaggedTemplateExpression<'a>> {
        let symbol = stable_receiver(bindings, receiver);
        self.track(bindings, receiver, links, symbol);
        let id = symbol?;
        if !self.collected.insert(id) {
            return None;
        }
        // Initializer calls already visit their complete inline chain. Only
        // a bare tag needs a candidate here, once per stable binding.
        match unwrap_ts_wrappers(bindings.initializer(id)?) {
            ast::Expression::TaggedTemplateExpression(tag) => Some(tag),
            _ => None,
        }
    }

    fn track<'a>(
        &mut self,
        bindings: &Bindings<'_, 'a>,
        receiver: &'a ast::Expression<'a>,
        links: &[&'a ast::CallExpression<'a>],
        symbol: Option<SymbolId>,
    ) {
        let outer = links[0];
        let nodes = bindings.semantic.nodes();
        if let Some(id) = symbol {
            // A nested function can run before the enclosing statement.
            for parent in nodes.ancestors(outer.node_id.get()) {
                if matches!(
                    parent.kind(),
                    AstKind::Function(_) | AstKind::ArrowFunctionExpression(_)
                ) {
                    break;
                }
                if self
                    .closed
                    .get(&(id, parent.id()))
                    .is_some_and(|end| *end <= outer.span.start)
                {
                    return;
                }
            }
        }
        if !links
            .iter()
            .rev()
            .find_map(|link| {
                argument(link).map_or(Some(false), |expr| bindings.closes_name(expr, 0))
            })
            .unwrap_or(false)
        {
            bindings.pieces(receiver, &mut self.extended, &mut HashSet::new());
            return;
        }
        let Some(id) = symbol else { return };
        let statement = nodes.parent_id(outer.node_id.get());
        // An if without braces has an expression statement too, but its
        // parent isn't a statement list. A braced arm protects only that arm.
        if matches!(nodes.kind(statement), AstKind::ExpressionStatement(_))
            && matches!(
                nodes.parent_kind(statement),
                AstKind::BlockStatement(_) | AstKind::FunctionBody(_) | AstKind::Program(_)
            )
        {
            self.closed
                .insert((id, nodes.parent_id(statement)), outer.span.end);
        }
    }
}

fn stable_receiver<'a>(
    bindings: &Bindings<'_, 'a>,
    mut expr: &'a ast::Expression<'a>,
) -> Option<SymbolId> {
    for _ in 0..super::super::fragments::MAX_DEPTH {
        let ast::Expression::Identifier(name) = unwrap_ts_wrappers(expr) else {
            return None;
        };
        let symbol = bindings.symbol(name)?;
        expr = bindings.initializer(symbol)?;
        if !matches!(unwrap_ts_wrappers(expr), ast::Expression::Identifier(_)) {
            return Some(symbol);
        }
    }
    None
}
