//! Mutations make an initializer incomplete, but its readable inputs still matter.
use super::{shared, unwrap_ts_wrappers, Bindings};
use oxc_ast::ast::{
    CallExpression, Expression, IdentifierReference, Program, SimpleAssignmentTarget,
    UnaryExpression,
};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

pub(super) fn affects(
    program: &Program<'_>,
    bindings: &Bindings<'_>,
    values: &[&Expression<'_>],
) -> bool {
    // The shared assignment reader includes destructuring, updates and member chains.
    let mut writes = Writes(shared::reassigned_program_names(program));
    // The ordinary module.exports assignment defines the config. Only
    // subsequent writes through that object are evidence of mutation.
    writes.0.remove("module");
    writes.visit_program(program);
    if writes.0.contains("module") || writes.0.contains("exports") {
        return true;
    }
    let mut pending: Vec<_> = writes.0.into_iter().collect();
    let mut changed = BTreeSet::new();
    while let Some(name) = pending.pop() {
        let Some(value) = bindings.get(&name) else {
            continue;
        };
        if changed.insert(name) {
            // A write through an alias of config.plugins also changes config.
            pending.extend(root(value));
        }
    }
    if changed.is_empty() {
        return false;
    }
    let mut reads = Reads::default();
    for value in values {
        reads.visit_expression(value);
    }
    let mut seen = BTreeSet::new();
    while let Some(name) = reads.0.pop() {
        if changed.contains(&name) {
            return true;
        }
        if let Some(value) = bindings.get(&name) {
            if seen.insert(name) {
                reads.visit_expression(value);
            }
        }
    }
    false
}

#[derive(Default)]
struct Reads(Vec<String>);

impl<'a> Visit<'a> for Reads {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.0.push(id.name.to_string());
    }
}

fn root<'a>(mut expr: &'a Expression<'a>) -> Option<String> {
    loop {
        expr = unwrap_ts_wrappers(expr);
        if let Expression::Identifier(id) = expr {
            return Some(id.name.to_string());
        }
        expr = expr.get_member_expr()?.object();
    }
}

struct Writes(BTreeSet<String>);

impl<'a> Visit<'a> for Writes {
    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        if let Some(member) = target.as_member_expression() {
            if member.object().get_member_expr().is_some()
                && root(member.object()).as_deref() == Some("module")
            {
                self.0.insert("module".into());
            }
        }
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_unary_expression(&mut self, expr: &UnaryExpression<'a>) {
        if expr.operator.is_delete() {
            self.0.extend(root(&expr.argument));
        }
        walk::walk_unary_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        if let Some(member) = call.callee.get_member_expr() {
            let object = member.object();
            let name = member.static_property_name();
            let method = name.as_ref().and_then(|name| name.as_str());
            match method {
                Some(
                    "push" | "pop" | "shift" | "unshift" | "splice" | "fill" | "copyWithin"
                    | "sort" | "reverse",
                ) => self.0.extend(root(object)),
                Some(
                    "assign" | "defineProperty" | "defineProperties" | "setPrototypeOf" | "set"
                    | "deleteProperty",
                ) if object.is_specific_id("Object") || object.is_specific_id("Reflect") => {
                    self.0.extend(
                        call.arguments
                            .first()
                            .and_then(|arg| arg.as_expression())
                            .and_then(root),
                    );
                }
                Some("call" | "apply") if object.get_member_expr().is_some() => {
                    self.0.extend(
                        call.arguments
                            .first()
                            .and_then(|arg| arg.as_expression())
                            .and_then(root),
                    );
                }
                None => self.0.extend(root(object)),
                _ => {}
            }
        }
        // A helper receiving the object by reference can modify it.
        if matches!(call.callee, Expression::Identifier(_)) {
            for argument in &call.arguments {
                self.0.extend(argument.as_expression().and_then(root));
            }
        }
        walk::walk_call_expression(self, call);
    }
}
