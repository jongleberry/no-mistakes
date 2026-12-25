//! Fluent `.append(..).append(..)` chains.

use super::super::variants::Recovered;
use super::super::{resolve, ScopeVisitor};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression};

// A fluent statement `q.append(a).append(b)` mutates the tracked builder `q`
// once per link, in source order. The outermost call applies every link and
// marks the inner calls so the walk, which visits them next, does not apply
// them a second time.
pub(in crate::embedded::walk) struct Chain<'a> {
    pub(in crate::embedded::walk) root: String,
    /// Innermost link first.
    pub(in crate::embedded::walk) links: Vec<&'a CallExpression<'a>>,
}

/// The links of `call` when it is `ident.append(..).append(..)…` with at
/// least two links. A single link is the ordinary direct append.
pub(in crate::embedded::walk) fn chain<'a>(call: &'a CallExpression<'a>) -> Option<Chain<'a>> {
    let mut links = Vec::new();
    let mut current = call;
    let root = loop {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&current.callee) else {
            return None;
        };
        if member.property.name != "append" || member.optional || current.optional {
            return None;
        }
        links.push(current);
        match unwrap_ts_wrappers(&member.object) {
            Expression::Identifier(id) => break id.name.to_string(),
            Expression::CallExpression(inner) => current = inner,
            _ => return None,
        }
    };
    links.reverse();
    (links.len() >= 2).then_some(Chain { root, links })
}

impl ScopeVisitor<'_> {
    /// Marks every link but the outermost as applied by the outer call.
    pub(in crate::embedded::walk) fn consume_inner_links(&mut self, chain: &Chain<'_>) {
        for link in &chain.links[..chain.links.len() - 1] {
            self.consumed_links.insert(link.span.start);
        }
    }

    /// The alternatives of the root after each link, in order.
    pub(in crate::embedded::walk) fn chain_variants(
        &self,
        chain: &Chain<'_>,
    ) -> Option<Vec<Recovered>> {
        let binding = self.lookup(&chain.root)?;
        if binding.variants_limit {
            crate::embedded::forms_limit::note();
        }
        let mut current = binding.variants;
        for link in &chain.links {
            current = current.and_then(|prefix| self.append_step(&chain.root, prefix, link));
        }
        current
    }

    /// Applies each link's text to the root's recovered SQL.
    pub(in crate::embedded::walk) fn apply_chain(&mut self, chain: &Chain<'_>) {
        for link in &chain.links {
            resolve::apply_append_to(self, &chain.root, link);
        }
    }
}
