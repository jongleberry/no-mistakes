use super::{projection, targets::target_identifier, unwrap_ts_wrappers, Mutations};
use oxc_ast::ast::{
    BindingPattern, Expression, IdentifierReference, PropertyKey, VariableDeclarator,
};
use oxc_ast_visit::Visit;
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

    fn shape(&self, id: &IdentifierReference<'_>, scope: &Scoping) -> Option<&projection::Shape> {
        scope
            .get_reference(id.reference_id())
            .symbol_id()
            .and_then(|s| self.arrays.get(&s))
    }

    // Only follow copies that cannot introduce new elements.
    pub fn scalar_array(&self, expr: &Expression<'_>, scope: &Scoping) -> bool {
        let mut value = unwrap_ts_wrappers(expr);
        while let Expression::CallExpression(call) = value {
            let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee)
            else {
                return false;
            };
            if !matches!(
                member.property.name.as_str(),
                "slice" | "filter" | "toSorted" | "toReversed"
            ) {
                return false;
            }
            value = unwrap_ts_wrappers(&member.object);
        }
        matches!(value, Expression::Identifier(id) if matches!(self.shape(id, scope), Some(projection::Shape::Scalars)))
    }

    pub fn scalar_param(
        &self,
        receiver: SymbolId,
        pattern: &BindingPattern<'_>,
        symbol: SymbolId,
    ) -> bool {
        match (self.arrays.get(&receiver), pattern) {
            (Some(projection::Shape::Scalars), BindingPattern::BindingIdentifier(_)) => true,
            (Some(projection::Shape::Fields(fields)), BindingPattern::ObjectPattern(obj)) =>
                obj.properties.iter().any(|p| matches!(&p.key, PropertyKey::StaticIdentifier(key) if fields.contains(key.name.as_str()))
                    && matches!(&p.value, BindingPattern::BindingIdentifier(id) if id.symbol_id.get() == Some(symbol))
                ),
            _ => false,
        }
    }

    pub fn scalar_read(
        &self,
        expr: &Expression<'_>,
        scope: &Scoping,
        rows: &HashMap<SymbolId, SymbolId>,
    ) -> bool {
        let Some((root, depth)) = target_identifier(expr, 0) else {
            return false;
        };
        let shape = self.shape(root, scope);
        match unwrap_ts_wrappers(expr) {
            Expression::ComputedMemberExpression(_) => {
                depth == 1 && matches!(shape, Some(projection::Shape::Scalars))
            }
            Expression::StaticMemberExpression(m) => {
                let key = m.property.name.as_str();
                if depth == 1 && shape.is_some() {
                    return key == "length";
                }
                let row = match unwrap_ts_wrappers(&m.object) {
                    Expression::ComputedMemberExpression(_) if depth == 2 => shape,
                    Expression::Identifier(id) => scope
                        .get_reference(id.reference_id())
                        .symbol_id()
                        .and_then(|s| rows.get(&s))
                        .and_then(|s| self.arrays.get(s)),
                    _ => None,
                };
                matches!(row, Some(projection::Shape::Fields(fields)) if fields.contains(key))
            }
            _ => false,
        }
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
        } else if self.scalar_array(init, scope) {
            self.arrays.insert(dest, projection::Shape::Scalars);
        }
        self.connect(dest, init, Link::Alias, scope);
    }

    fn nested<'s>(&'s mut self, dest: SymbolId, scope: &'s Scoping) -> Nested<'s> {
        Nested {
            links: self,
            dest,
            scope,
        }
    }

    fn connect(&mut self, dest: SymbolId, expr: &Expression<'_>, mut kind: Link, scope: &Scoping) {
        let mut value = unwrap_ts_wrappers(expr);
        while let Expression::CallExpression(call) = value {
            if self.independent(value, scope) {
                return;
            }
            self.nested(dest, scope).visit_arguments(&call.arguments);
            let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
                return;
            };
            if matches!(
                m.property.name.as_str(),
                "includes" | "some" | "every" | "indexOf" | "findIndex" | "join"
            ) && matches!(unwrap_ts_wrappers(&m.object), Expression::Identifier(id) if self.shape(id, scope).is_some())
            {
                return;
            }
            if projection::copy_receiver(value) {
                kind = Link::Copy;
            }
            value = unwrap_ts_wrappers(&m.object);
        }
        if self.scalar_read(value, scope, &HashMap::new()) {
            return;
        }
        let Some((root, depth)) = target_identifier(value, 0) else {
            oxc_ast_visit::walk::walk_expression(&mut self.nested(dest, scope), value);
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

// A wrapper can retain rows from its arguments or callback results.
// Only deep writes through a containing value reach those rows.
struct Nested<'s> {
    links: &'s mut Links,
    dest: SymbolId,
    scope: &'s Scoping,
}

impl<'a> Visit<'a> for Nested<'_> {
    fn visit_expression(&mut self, expr: &Expression<'a>) {
        self.links.connect(self.dest, expr, Link::Copy, self.scope);
    }
}
