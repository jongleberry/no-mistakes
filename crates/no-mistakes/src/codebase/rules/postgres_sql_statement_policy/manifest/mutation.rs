use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, AssignmentTarget, CallExpression, Expression, IdentifierReference, NewExpression,
    Program, UnaryExpression, UnaryOperator, UpdateExpression, VariableDeclarator,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};
use targets::{call_receiver, chain_root, simple_target, target, target_identifier};

#[path = "mutation_callbacks.rs"]
mod callbacks;
#[path = "mutation_links.rs"]
mod links;
#[path = "mutation_params.rs"]
mod params;
#[path = "mutation_projection.rs"]
mod projection;
#[path = "mutation_shape.rs"]
mod shape;
#[path = "mutation_targets.rs"]
mod targets;

pub(super) fn propagated_names(program: &Program<'_>, scoping: &Scoping) -> Mutations {
    scan(program, scoping, true)
}

/// Module-scope names written, mutated, or passed to a callee anywhere in the
/// module. Shadowed local bindings do not count. `shared` is the subset whose
/// write can reach values shared with an array this binding was copied from.
#[derive(Default)]
pub(super) struct Mutations {
    pub mutated: HashSet<String>,
    pub mutated_globals: HashSet<String>,
    pub shared: HashSet<String>,
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
pub(super) fn mutated_names(program: &Program<'_>, scoping: &Scoping) -> Mutations {
    scan(program, scoping, false)
}

fn scan(program: &Program<'_>, scoping: &Scoping, propagate: bool) -> Mutations {
    let mut scan = Scan {
        links: links::Links::default(),
        copied: HashMap::new(),
        scoping,
        mutations: Mutations::default(),
        row_params: HashMap::new(),
        array_params: HashMap::new(),
        safe_object_values: super::object_values_spans::safe_object_values_spans(program, scoping),
    };
    scan.visit_program(program);
    if propagate {
        scan.links.apply(scoping, &mut scan.mutations);
    }
    scan.mutations
}

struct Scan<'s> {
    scoping: &'s Scoping,
    mutations: Mutations,
    links: links::Links,
    copied: HashMap<SymbolId, u32>,
    row_params: HashMap<SymbolId, SymbolId>,
    array_params: HashMap<SymbolId, SymbolId>,
    safe_object_values: HashSet<u32>,
}

impl Scan<'_> {
    fn note(&mut self, target: Option<(&IdentifierReference<'_>, usize)>, shared: bool) {
        let Some((identifier, depth)) = target else {
            return;
        };
        let reference = self.scoping.get_reference(identifier.reference_id());
        let Some(symbol) = reference.symbol_id() else {
            if matches!(identifier.name.as_str(), "Object" | "Array") {
                self.mutations.mutated_globals.insert(identifier.name.to_string());
            }
            return;
        };
        if !shared || depth > 0 {
            self.links.shapes.remove(&symbol);
        }
        // A subsequent assignment may reattach the original receiver.
        if depth == 0
            && !shared
            && self
                .copied
                .get(&symbol)
                .is_some_and(|end| identifier.span.start >= *end)
        {
            self.copied.remove(&symbol);
        }
        if depth > 0 || shared {
            self.links.writes.push((symbol, shared));
        }
        if self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id() {
            let name = identifier.name.to_string();
            self.mutations.mutated.insert(name.clone());
            if shared {
                self.mutations.shared.insert(name);
            }
        } else if depth > 0 || shared {
            let row = self.row_params.get(&symbol);
            if let Some(&receiver) = row.or_else(|| self.array_params.get(&symbol)) {
                let shared = shared || row.is_some();
                if !shared
                    && self
                        .copied
                        .get(&symbol)
                        .is_some_and(|end| identifier.span.start >= *end)
                {
                    return;
                }
                self.links.writes.push((receiver, shared));
                let name = self.scoping.symbol_name(receiver).to_owned();
                self.mutations.mutated.insert(name.clone());
                if shared {
                    self.mutations.shared.insert(name);
                }
            }
        }
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_variable_declarator(&mut self, decl: &VariableDeclarator<'a>) {
        self.links.record(decl, self.scoping);
        oxc_ast_visit::walk::walk_variable_declarator(self, decl);
    }

    fn visit_new_expression(&mut self, expr: &NewExpression<'a>) {
        for arg in &expr.arguments {
            self.escape(arg);
        }
        oxc_ast_visit::walk::walk_new_expression(self, expr);
    }

    fn visit_assignment_expression(&mut self, expr: &oxc_ast::ast::AssignmentExpression<'a>) {
        self.assignment(expr);
        oxc_ast_visit::walk::walk_assignment_expression(self, expr);
        // Record selected shapes after the target walk invalidates old bindings.
        if expr.left.is_assignment_target_pattern() {
            self.links.pattern(&expr.left, &expr.right, self.scoping);
        }
    }

    fn visit_assignment_target(&mut self, left: &AssignmentTarget<'a>) {
        let target = target(left);
        self.note(target, target.is_some_and(|(_, depth)| depth > 1));
        oxc_ast_visit::walk::walk_assignment_target(self, left);
    }

    // Oxc represents ({ rows } = value) without an AssignmentTarget for rows.
    fn visit_assignment_target_property_identifier(
        &mut self,
        property: &oxc_ast::ast::AssignmentTargetPropertyIdentifier<'a>,
    ) {
        self.note(Some((&property.binding, 0)), false);
        oxc_ast_visit::walk::walk_assignment_target_property_identifier(self, property);
    }

    fn visit_update_expression(&mut self, expr: &UpdateExpression<'a>) {
        let target = simple_target(&expr.argument);
        let shared = target.is_some_and(|(_, depth)| depth > 1);
        self.note(target, shared);
        oxc_ast_visit::walk::walk_update_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let receiver = call_receiver(call);
        let shared = receiver.is_some_and(|(_, depth)| depth > 0);
        self.note(receiver.map(|(id, depth)| (id, depth + 1)), shared);
        self.note_row_params(call);
        if !self.safe_object_values.contains(&call.span.start) {
            for argument in &call.arguments {
                self.escape(argument);
            }
        }
        oxc_ast_visit::walk::walk_call_expression(self, call);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator == UnaryOperator::Delete {
            let target = target_identifier(&expr.argument, 0);
            let shared = target.is_some_and(|(_, depth)| depth > 1);
            self.note(target, shared);
        }
        oxc_ast_visit::walk::walk_unary_expression(self, expr);
    }
}

#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mutation_tests.rs"]
mod tests;
