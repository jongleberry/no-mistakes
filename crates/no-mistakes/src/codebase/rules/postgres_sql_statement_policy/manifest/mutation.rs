use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, BindingPattern, CallExpression, Expression, IdentifierReference, Program,
    UnaryExpression, UnaryOperator, UpdateExpression,
};
use oxc_ast_visit::Visit;
use oxc_semantic::{Scoping, SymbolId};
use std::collections::{HashMap, HashSet};
use targets::{call_receiver, simple_target, target, target_identifier};

#[path = "mutation_targets.rs"]
mod targets;

/// Module-scope names that are assigned to, or mutated through a member write
/// or an array-mutating call, anywhere in the module: export declarations,
/// initializers, nested blocks, conditionals, loops and function bodies.
/// Whether such code runs is undecidable, so any occurrence disqualifies the
/// binding. A parameter or block-local variable that only shares the spelling
/// of a module binding is a different symbol and does not count. A module
/// binding, or part of one, passed as a call argument does count, because the
/// callee may mutate it. `shared` is the subset whose write can reach values
/// shared with an array this binding was copied or derived from.
#[derive(Default)]
pub(super) struct Mutations {
    pub mutated: HashSet<String>,
    pub shared: HashSet<String>,
}

pub(super) fn mutated_names(program: &Program<'_>, scoping: &Scoping) -> Mutations {
    let mut scan = Scan {
        scoping,
        mutations: Mutations::default(),
        row_params: HashMap::new(),
    };
    scan.visit_program(program);
    scan.mutations
}

struct Scan<'s> {
    scoping: &'s Scoping,
    mutations: Mutations,
    /// The module binding each callback row parameter iterates. A method
    /// callback is handed the array's own row objects, so a write to the
    /// parameter's members writes a row the receiver binding shares, whichever
    /// method invoked the callback.
    row_params: HashMap<SymbolId, String>,
}

impl Scan<'_> {
    fn note(&mut self, target: Option<(&IdentifierReference<'_>, usize)>, shared: bool) {
        let Some((identifier, depth)) = target else {
            return;
        };
        let reference = self.scoping.get_reference(identifier.reference_id());
        let Some(symbol) = reference.symbol_id() else {
            return;
        };
        if self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id() {
            let name = identifier.name.to_string();
            self.mutations.mutated.insert(name.clone());
            if shared {
                self.mutations.shared.insert(name);
            }
        } else if depth > 0 || shared {
            // Reassigning the parameter itself writes nothing the array holds;
            // a member write or an escape does, and the row is shared.
            if let Some(name) = self.row_params.get(&symbol).cloned() {
                self.mutations.mutated.insert(name.clone());
                self.mutations.shared.insert(name);
            }
        }
    }

    /// The module binding a callback method call iterates, when the receiver
    /// chain starts at a module-scope name. Copying and in-place array methods
    /// both carry the root's row objects into their result, so the chain is
    /// walked through any static member call.
    fn receiver_module_name(&self, call: &CallExpression<'_>) -> Option<String> {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return None;
        };
        let root = chain_root(&member.object)?;
        let reference = self.scoping.get_reference(root.reference_id());
        let module = reference.symbol_id().is_some_and(|symbol| {
            self.scoping.symbol_scope_id(symbol) == self.scoping.root_scope_id()
        });
        module.then(|| root.name.to_string())
    }

    fn note_row_params(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
            return;
        };
        let method = member.property.name.as_str();
        let Some(name) = self.receiver_module_name(call) else {
            return;
        };
        for argument in &call.arguments {
            let params = match argument.as_expression().map(unwrap_ts_wrappers) {
                Some(Expression::ArrowFunctionExpression(arrow)) => &arrow.params,
                Some(Expression::FunctionExpression(function)) => &function.params,
                _ => continue,
            };
            for (index, param) in params.items.iter().enumerate() {
                if !row_parameter(method, index, call.arguments.len() > 1) {
                    continue;
                }
                if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                    if let Some(symbol) = id.symbol_id.get() {
                        self.row_params.insert(symbol, name.clone());
                    }
                }
            }
        }
    }
}

/// The root binding of a static member-call chain, if it starts from one.
fn chain_root<'a, 'b>(expr: &'b Expression<'a>) -> Option<&'b IdentifierReference<'a>> {
    match unwrap_ts_wrappers(expr) {
        Expression::Identifier(identifier) => Some(identifier),
        Expression::CallExpression(call) => {
            let Expression::StaticMemberExpression(member) = unwrap_ts_wrappers(&call.callee) else {
                return None;
            };
            chain_root(&member.object)
        }
        _ => None,
    }
}

/// Whether a callback parameter at `index` can be one of the array's rows.
/// Iteration methods hand the element as the first parameter. A reducer hands
/// it as the second; its accumulator starts as the first row only when the
/// reduce is unseeded, and a seeded accumulator that stays independent of the
/// rows is not one of them. A sort comparator is handed two rows. An unknown
/// method's parameters may all carry rows.
fn row_parameter(method: &str, index: usize, seeded: bool) -> bool {
    match method {
        "reduce" | "reduceRight" => index == 1 || (index == 0 && !seeded),
        "sort" => index <= 1,
        "every" | "filter" | "find" | "findIndex" | "findLast" | "findLastIndex" | "flatMap"
        | "forEach" | "map" | "some" => index == 0,
        _ => true,
    }
}

impl<'a> Visit<'a> for Scan<'_> {
    fn visit_assignment_expression(&mut self, expr: &AssignmentExpression<'a>) {
        let target = target(&expr.left);
        let shared = target.is_some_and(|(_, depth)| depth > 1);
        self.note(target, shared);
        oxc_ast_visit::walk::walk_assignment_expression(self, expr);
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
        self.note(receiver, shared);
        self.note_row_params(call);
        // A callee can mutate a row or array it is handed, and tracing it is
        // out of scope, so part of a module binding passed as an argument is
        // not provably static. Even the root array carries its rows with it.
        for argument in &call.arguments {
            self.note(
                argument
                    .as_expression()
                    .and_then(|expression| target_identifier(expression, 0)),
                true,
            );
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
#[cfg(all(test, any(nm_shard_all, nm_shard_1)))]
#[path = "mutation_callback_tests.rs"]
mod callback_tests;
