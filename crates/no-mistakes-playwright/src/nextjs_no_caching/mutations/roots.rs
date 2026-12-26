use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, ChainElement, Expression, IdentifierReference};
use oxc_semantic::{Scoping, SymbolId};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct MemberRoot<'a> {
    pub(super) ident: &'a IdentifierReference<'a>,
    pub(super) deep: bool,
}

pub(super) fn member_root<'a>(expr: &'a Expression<'a>) -> Option<MemberRoot<'a>> {
    let mut depth = 0usize;
    let mut cur = expr;
    loop {
        cur = unwrap_ts_wrappers(cur);
        match cur {
            Expression::Identifier(id) if depth > 0 => {
                return Some(MemberRoot {
                    ident: id,
                    deep: depth >= 2,
                });
            }
            Expression::StaticMemberExpression(m) => {
                depth += 1;
                cur = &m.object;
            }
            Expression::ComputedMemberExpression(m) => {
                depth += 1;
                cur = &m.object;
            }
            Expression::PrivateFieldExpression(m) => {
                depth += 1;
                cur = &m.object;
            }
            Expression::ChainExpression(c) => match &c.expression {
                ChainElement::StaticMemberExpression(m) => {
                    depth += 1;
                    cur = &m.object;
                }
                ChainElement::ComputedMemberExpression(m) => {
                    depth += 1;
                    cur = &m.object;
                }
                ChainElement::PrivateFieldExpression(m) => {
                    depth += 1;
                    cur = &m.object;
                }
                ChainElement::TSNonNullExpression(e) => cur = &e.expression,
                ChainElement::CallExpression(_) => return None,
            },
            _ => return None,
        }
    }
}

pub(super) fn root_ident<'a>(expr: &'a Expression<'a>) -> Option<&'a IdentifierReference<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(id),
        other => member_root(other).map(|m| m.ident),
    }
}

pub(super) fn symbol_for_ref(scoping: &Scoping, id: &IdentifierReference<'_>) -> Option<SymbolId> {
    let reference = scoping.get_reference(id.reference_id.get()?);
    reference.symbol_id()
}

pub(super) fn is_non_mutating_call(callee: &Expression<'_>) -> bool {
    match callee {
        Expression::Identifier(id) => id.name == "fetch",
        Expression::StaticMemberExpression(m) => {
            m.property.name == "freeze"
                && matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id) if id.name == "Object")
        }
        _ => false,
    }
}

#[derive(Default)]
pub(super) struct RefEdges {
    aliases: FxHashMap<SymbolId, Vec<SymbolId>>,
    spread_copies: FxHashMap<SymbolId, Vec<SymbolId>>,
    nested_owners: FxHashMap<SymbolId, Vec<SymbolId>>,
    nested_targets: FxHashMap<SymbolId, Vec<SymbolId>>,
}

impl RefEdges {
    fn add(map: &mut FxHashMap<SymbolId, Vec<SymbolId>>, from: SymbolId, to: SymbolId) {
        if from != to {
            map.entry(from).or_default().push(to);
        }
    }

    pub(super) fn add_alias(&mut self, left: SymbolId, right: SymbolId) {
        Self::add(&mut self.aliases, left, right);
        Self::add(&mut self.aliases, right, left);
    }

    pub(super) fn add_spread_copy(&mut self, lhs: SymbolId, rhs: SymbolId) {
        Self::add(&mut self.spread_copies, lhs, rhs);
        Self::add(&mut self.spread_copies, rhs, lhs);
    }

    pub(super) fn add_nested_ref(&mut self, owner: SymbolId, target: SymbolId) {
        Self::add(&mut self.nested_owners, target, owner);
        Self::add(&mut self.nested_targets, owner, target);
    }

    pub(super) fn add_rhs_ref(&mut self, scoping: &Scoping, lhs: SymbolId, rhs: &Expression<'_>) {
        if let Expression::Identifier(id) = unwrap_ts_wrappers(rhs) {
            if let Some(sym) = symbol_for_ref(scoping, id) {
                self.add_alias(lhs, sym);
            }
        } else if let Some(member) = member_root(rhs) {
            if let Some(owner) = symbol_for_ref(scoping, member.ident) {
                self.add_nested_ref(owner, lhs);
            }
        }
    }

    pub(super) fn add_pattern_refs(
        &mut self,
        scoping: &Scoping,
        pattern: &BindingPattern<'_>,
        init: &Expression<'_>,
    ) {
        if let Some(owner) = root_ident(init).and_then(|id| symbol_for_ref(scoping, id)) {
            for id in pattern.get_binding_identifiers() {
                if let Some(sym) = id.symbol_id.get() {
                    self.add_nested_ref(owner, sym);
                }
            }
        }
    }

    pub(super) fn propagate(
        &self,
        scoping: &Scoping,
        mut shallow: FxHashSet<SymbolId>,
        mut deep: FxHashSet<SymbolId>,
    ) -> FxHashSet<u32> {
        shallow.extend(deep.iter().copied());
        let mut deep_queue: Vec<SymbolId> = deep.iter().copied().collect();
        let mut shallow_queue: Vec<SymbolId> = shallow.iter().copied().collect();
        while !deep_queue.is_empty() || !shallow_queue.is_empty() {
            while let Some(sym) = deep_queue.pop() {
                for &next in self
                    .aliases
                    .get(&sym)
                    .into_iter()
                    .flatten()
                    .chain(self.spread_copies.get(&sym).into_iter().flatten())
                    .chain(self.nested_targets.get(&sym).into_iter().flatten())
                {
                    if deep.insert(next) {
                        deep_queue.push(next);
                        if shallow.insert(next) {
                            shallow_queue.push(next);
                        }
                    }
                }
            }
            while let Some(sym) = shallow_queue.pop() {
                for &next in self.aliases.get(&sym).into_iter().flatten() {
                    if shallow.insert(next) {
                        shallow_queue.push(next);
                    }
                }
                for &owner in self.nested_owners.get(&sym).into_iter().flatten() {
                    if deep.insert(owner) {
                        deep_queue.push(owner);
                    }
                    if shallow.insert(owner) {
                        shallow_queue.push(owner);
                    }
                }
            }
        }
        shallow
            .into_iter()
            .map(|sym| scoping.symbol_span(sym).start)
            .collect()
    }
}
