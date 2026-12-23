//! Which uses of a candidate transaction handle keep it under local control.
use super::handle_syntax::{frame, is_called, is_const, member_of, parent, DISPOSE};
use oxc_ast::ast::{BindingPattern, VariableDeclarator};
use oxc_ast::AstKind;
use oxc_semantic::{NodeId, Semantic};
use oxc_span::GetSpan;
use oxc_syntax::symbol::SymbolId;
use std::collections::BTreeSet;

pub(super) struct Uses<'s, 'a> {
    pub(super) semantic: &'s Semantic<'a>,
    pub(super) declared_in: NodeId,
    pub(super) client_properties: BTreeSet<String>,
    /// Constants bound to a property of the handle, as (binding start, symbol).
    pub(super) aliases: Vec<(u32, SymbolId)>,
}

impl<'s, 'a> Uses<'s, 'a> {
    pub(super) fn new(semantic: &'s Semantic<'a>, declarator: NodeId) -> Self {
        Self {
            semantic,
            declared_in: frame(semantic, declarator),
            client_properties: BTreeSet::new(),
            aliases: Vec::new(),
        }
    }

    /// True when every value use of `symbol` is one the flow pass models.
    pub(super) fn stays_local(&mut self, symbol: SymbolId, is_alias: bool) -> bool {
        let semantic = self.semantic;
        semantic
            .scoping()
            .get_resolved_references(symbol)
            .filter(|reference| !reference.flags().is_type_only())
            .all(|reference| {
                let node = reference.node_id();
                frame(semantic, node) == self.declared_in && self.use_is_local(node, is_alias)
            })
    }

    fn use_is_local(&mut self, node: NodeId, is_alias: bool) -> bool {
        let semantic = self.semantic;
        if let Some((member, name)) = member_of(semantic, node) {
            let Some(name) = name else {
                return false;
            };
            if is_alias {
                return name == "query" && is_called(semantic, member);
            }
            if matches!(name.as_str(), "query" | "rollback" | "commit" | DISPOSE)
                && is_called(semantic, member)
            {
                return true;
            }
            return self.use_of_property(member, name);
        }
        if is_alias {
            return false;
        }
        let (above, span) = parent(semantic, node);
        match semantic.nodes().kind(above) {
            AstKind::CallExpression(call) => call.callee.span() == span,
            AstKind::VariableDeclarator(declarator) => {
                is_const(semantic, above) && self.destructured(declarator)
            }
            _ => false,
        }
    }

    /// `handle.name.query(...)` or `const client = handle.name`.
    fn use_of_property(&mut self, member: NodeId, name: String) -> bool {
        let semantic = self.semantic;
        self.client_properties.insert(name);
        if let Some((query, method)) = member_of(semantic, member) {
            return method.as_deref() == Some("query") && is_called(semantic, query);
        }
        let (above, _) = parent(semantic, member);
        let AstKind::VariableDeclarator(declarator) = semantic.nodes().kind(above) else {
            return false;
        };
        is_const(semantic, above) && self.alias(&declarator.id)
    }

    /// `const { client } = handle`, without a rest element or nested pattern.
    fn destructured(&mut self, declarator: &VariableDeclarator<'_>) -> bool {
        let BindingPattern::ObjectPattern(pattern) = &declarator.id else {
            return false;
        };
        pattern.rest.is_none()
            && pattern.properties.iter().all(|entry| {
                let Some(name) = no_mistakes_ts_facts::ast::property_key_name(&entry.key) else {
                    return false;
                };
                self.client_properties.insert(name.into_owned());
                self.alias(&entry.value)
            })
    }

    fn alias(&mut self, pattern: &BindingPattern<'_>) -> bool {
        let BindingPattern::BindingIdentifier(binding) = pattern else {
            return false;
        };
        let Some(symbol) = binding.symbol_id.get() else {
            return false;
        };
        self.aliases.push((binding.span.start, symbol));
        true
    }
}
