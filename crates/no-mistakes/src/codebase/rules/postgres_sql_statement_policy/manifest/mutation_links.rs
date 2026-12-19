use super::{projection, targets::target_identifier, unwrap_ts_wrappers, Mutations};
use oxc_ast::ast::{
    ArrayExpressionElement, BindingPattern, Expression, IdentifierReference, VariableDeclarator,
};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};

#[derive(Clone, Copy)]
enum Link {
    Alias,
    Row,
    Copy,
}

/// Mutation provenance is independent of whether an initializer is exportable.
#[derive(Default)]
pub(super) struct Links {
    edges: HashMap<SymbolId, Vec<(SymbolId, Link)>>,
    arrays: HashMap<SymbolId, projection::Shape>,
    pub writes: Vec<(SymbolId, bool)>,
}

impl Links {
    pub fn independent(&self, expr: &Expression<'_>, scope: &Scoping) -> bool {
        matches!(unwrap_ts_wrappers(expr), Expression::CallExpression(call)
            if projection::fresh(call, scope, &self.arrays))
    }

    pub fn array(&self, id: &IdentifierReference<'_>, scope: &Scoping) -> bool {
        scope
            .get_reference(id.reference_id())
            .symbol_id()
            .is_some_and(|s| self.arrays.contains_key(&s))
    }

    pub fn record(&mut self, decl: &VariableDeclarator<'_>, scope: &Scoping) {
        let (BindingPattern::BindingIdentifier(id), Some(expr)) = (&decl.id, &decl.init) else {
            return;
        };
        let Some(dest) = id.symbol_id.get() else {
            return;
        };
        let init = unwrap_ts_wrappers(expr);
        if let Expression::ArrayExpression(a) = init {
            self.arrays.insert(dest, projection::shape(a));
        }
        self.connect(dest, init, Link::Alias, scope);
    }

    fn connect(&mut self, dest: SymbolId, expr: &Expression<'_>, mut kind: Link, scope: &Scoping) {
        let mut value = unwrap_ts_wrappers(expr);
        while let Expression::CallExpression(call) = value {
            let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
                return;
            };
            if projection::fresh(call, scope, &self.arrays) {
                return;
            }
            if projection::copy_receiver(value) {
                kind = Link::Copy;
            }
            value = unwrap_ts_wrappers(&m.object);
        }
        if let Expression::ArrayExpression(a) = value {
            for element in &a.elements {
                match element {
                    ArrayExpressionElement::SpreadElement(spread) => {
                        self.connect(dest, &spread.argument, Link::Copy, scope)
                    }
                    _ => {
                        if let Some(value) = element.as_expression() {
                            self.connect(dest, value, Link::Copy, scope);
                        }
                    }
                }
            }
            return;
        }
        let Some((root, depth)) = target_identifier(value, 0) else {
            return;
        };
        let Some(src) = scope.get_reference(root.reference_id()).symbol_id() else {
            return;
        };
        if depth > 0 && matches!(kind, Link::Alias) {
            kind = Link::Row;
        }
        self.edges.entry(dest).or_default().push((src, kind));
    }

    pub fn apply(mut self, scope: &Scoping, out: &mut Mutations) {
        let mut seen = HashSet::new();
        while let Some((dest, deep)) = self.writes.pop() {
            if !seen.insert((dest, deep)) {
                continue;
            }
            for &(src, kind) in self.edges.get(&dest).into_iter().flatten() {
                if matches!(kind, Link::Copy) && !deep {
                    continue;
                }
                let shared = deep || matches!(kind, Link::Row);
                if scope.symbol_scope_id(src) == scope.root_scope_id() {
                    out.mutated.insert(scope.symbol_name(src).to_owned());
                }
                self.writes.push((src, shared));
            }
        }
    }
}
