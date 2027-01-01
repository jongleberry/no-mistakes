use super::{projection, targets::target_identifier, unwrap_ts_wrappers, Mutations};
use oxc_ast::ast::{ArrayExpressionElement, BindingPattern, Expression, VariableDeclarator};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};

#[path = "mutation_destructure.rs"]
mod destructure;
#[path = "mutation_object_pattern.rs"]
mod object_pattern;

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
    pub(super) shapes: HashMap<SymbolId, super::shape::Shape>,
    pub writes: Vec<(SymbolId, bool)>,
    pub(super) object_patterns: bool,
}

impl Links {
    pub fn record(&mut self, decl: &VariableDeclarator<'_>, scope: &Scoping) {
        if let (BindingPattern::ArrayPattern(pattern), Some(expr)) = (&decl.id, &decl.init) {
            let array = self.shape(expr, scope);
            let element = array.element();
            if let Some(rest) = &pattern.rest {
                for id in rest.argument.get_binding_identifiers() {
                    if let Some(dest) = id.symbol_id.get() {
                        self.connect(dest, expr, Link::Copy, scope);
                        self.shapes.insert(dest, array.clone());
                    }
                }
            }
            for item in pattern
                .elements
                .iter()
                .filter_map(|e| e.as_binding_pattern())
            {
                for id in item.get_binding_identifiers() {
                    if let Some(dest) = id.symbol_id.get() {
                        let shape = element.binding(item, dest);
                        if !shape.scalar() {
                            self.connect(dest, expr, Link::Row, scope);
                        }
                        self.shapes.insert(dest, shape);
                    }
                }
            }
            return;
        }
        if self.object_patterns {
            if let (BindingPattern::ObjectPattern(pattern), Some(expr)) = (&decl.id, &decl.init) {
                self.record_object_pattern(pattern, expr, scope);
                return;
            }
        }
        let (BindingPattern::BindingIdentifier(id), Some(expr)) = (&decl.id, &decl.init) else {
            return;
        };
        let Some(dest) = id.symbol_id.get() else {
            return;
        };
        let init = unwrap_ts_wrappers(expr);
        self.shapes.insert(dest, self.shape(init, scope));
        self.connect(dest, init, Link::Alias, scope);
    }

    pub fn row(&mut self, dest: SymbolId, receiver: SymbolId) {
        self.edges
            .entry(dest)
            .or_default()
            .push((receiver, Link::Row));
    }

    pub fn assign(&mut self, dest: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        self.connect(dest, value, Link::Alias, scope);
    }

    fn nested<'s>(&'s mut self, dest: SymbolId, scope: &'s Scoping) -> Nested<'s> {
        Nested {
            links: self,
            dest,
            scope,
        }
    }

    fn connect(&mut self, dest: SymbolId, expr: &Expression<'_>, mut kind: Link, scope: &Scoping) {
        if self.scalar_read(expr, scope) {
            return;
        }
        let mut value = unwrap_ts_wrappers(expr);
        while let Expression::CallExpression(call) = value {
            if self.independent(value, scope) {
                return;
            }
            self.nested(dest, scope).visit_arguments(&call.arguments);
            let Expression::StaticMemberExpression(m) = unwrap_ts_wrappers(&call.callee) else {
                return;
            };
            // Selecting a single element crosses the shallow copy boundary.
            if matches!(kind, Link::Alias)
                && matches!(m.property.name.as_str(), "find" | "findLast" | "at")
            {
                kind = Link::Row;
            } else if projection::copy_receiver(value) && matches!(kind, Link::Alias) {
                kind = Link::Copy;
            }
            value = unwrap_ts_wrappers(&m.object);
        }
        if self.scalar_read(value, scope) {
            return;
        }
        if let Expression::ComputedMemberExpression(member) = value {
            if matches!(kind, Link::Alias) {
                self.connect(dest, &member.object, Link::Row, scope);
                return;
            }
        }
        if let (Link::Row, Expression::ArrayExpression(array)) = (kind, value) {
            // A spread copies slots but preserves the selected row's identity.
            for element in &array.elements {
                if let ArrayExpressionElement::SpreadElement(spread) = element {
                    self.connect(dest, &spread.argument, Link::Row, scope);
                } else {
                    self.nested(dest, scope)
                        .visit_array_expression_element(element);
                }
            }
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
