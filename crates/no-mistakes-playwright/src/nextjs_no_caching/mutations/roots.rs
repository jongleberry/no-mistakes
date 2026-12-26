use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{ChainElement, Expression};
use rustc_hash::{FxHashMap, FxHashSet};

pub(super) struct MemberRoot<'a> {
    pub(super) name: &'a str,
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
                    name: id.name.as_str(),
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

pub(super) fn root_identifier<'a>(expr: &'a Expression<'a>) -> Option<&'a str> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(id) => Some(id.name.as_str()),
        other => member_root(other).map(|m| m.name),
    }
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
    aliases: FxHashMap<String, Vec<String>>,
    spread_copies: FxHashMap<String, Vec<String>>,
    nested_owners: FxHashMap<String, Vec<String>>,
    nested_targets: FxHashMap<String, Vec<String>>,
}

impl RefEdges {
    fn add(map: &mut FxHashMap<String, Vec<String>>, from: &str, to: &str) {
        if from != to {
            map.entry(from.to_string())
                .or_default()
                .push(to.to_string());
        }
    }

    pub(super) fn add_alias(&mut self, left: &str, right: &str) {
        Self::add(&mut self.aliases, left, right);
        Self::add(&mut self.aliases, right, left);
    }

    pub(super) fn add_spread_copy(&mut self, lhs: &str, rhs: &str) {
        Self::add(&mut self.spread_copies, lhs, rhs);
        Self::add(&mut self.spread_copies, rhs, lhs);
    }

    pub(super) fn add_nested_ref(&mut self, owner: &str, target: &str) {
        Self::add(&mut self.nested_owners, target, owner);
        Self::add(&mut self.nested_targets, owner, target);
    }

    pub(super) fn propagate(
        &self,
        mut shallow: FxHashSet<String>,
        mut deep: FxHashSet<String>,
    ) -> FxHashSet<String> {
        shallow.extend(deep.iter().cloned());
        let mut deep_queue: Vec<String> = deep.iter().cloned().collect();
        while let Some(name) = deep_queue.pop() {
            for next in self
                .aliases
                .get(&name)
                .into_iter()
                .flatten()
                .chain(self.spread_copies.get(&name).into_iter().flatten())
                .chain(self.nested_targets.get(&name).into_iter().flatten())
            {
                if deep.insert(next.clone()) {
                    shallow.insert(next.clone());
                    deep_queue.push(next.clone());
                }
            }
        }
        let mut shallow_queue: Vec<String> = shallow.iter().cloned().collect();
        while let Some(name) = shallow_queue.pop() {
            for next in self
                .aliases
                .get(&name)
                .into_iter()
                .flatten()
                .chain(self.nested_owners.get(&name).into_iter().flatten())
            {
                if shallow.insert(next.clone()) {
                    shallow_queue.push(next.clone());
                }
            }
        }
        shallow
    }
}
