use super::super::for_each_bound_name;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentTarget, ForStatementLeft, FormalParameters, Function,
    Program, SimpleAssignmentTarget, UpdateExpression, VariableDeclaration,
    VariableDeclarationKind,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;
use std::collections::HashSet;

mod names;

use names::record_declarator_reassignment;
pub(in crate::embedded::walk) use names::{for_each_assigned_name, for_each_loop_target_name};

/// Names assigned anywhere in the program, e.g. `build = externalBuilder;`,
/// `({ build } = providers);`, `for (build of providers)`,
/// `for (var build of providers) {}`, or `var build = externalBuilder;`
/// reassigning a hoisted `function build() {}` directly, through
/// destructuring, through a for-in/for-of loop target (plain, or declared
/// with `var`), or through a same-named re-declaration with an initializer.
/// A `let`/`const` loop target is lexically scoped to the loop and is
/// deliberately excluded — see the `visit_for_statement_left` doc comment
/// below. Drop reassigned functions so calls never resolve through stale bodies.
///
/// A declarator's own initializer is exempted from counting as a
/// reassignment when it is itself a same-file callable-helper shape
/// (`function`/arrow expression, matching [`shadows::is_function_shaped`])
/// declared `const` — see [`record_declarator_reassignment`] for why the
/// exemption is narrowed to that one declaration kind.
#[derive(Default)]
pub(crate) struct ReassignedNames<'a> {
    pub(super) member_write: bool,
    pub(super) read_argument: bool,
    pub(super) awaited: bool,
    pub(super) projections: u8,
    names: HashSet<&'a str>,
    shadowed_conversions: HashSet<&'a str>,
    param_stack: Vec<HashSet<&'a str>>,
}

impl<'a> ReassignedNames<'a> {
    pub(crate) fn collect(program: &Program<'a>) -> Self {
        let mut reassigned = Self::default();
        reassigned.visit_program(program);
        reassigned
    }

    pub(crate) fn contains(&self, name: &str) -> bool {
        self.names.contains(name)
    }

    pub(crate) fn intrinsic_conversion(&self, name: &str) -> bool {
        matches!(name, "String" | "Number" | "Boolean")
            && !self.shadowed_conversions.contains(name)
            && !self.contains(name)
    }

    fn records_name(&self, name: &str) -> bool {
        !self
            .param_stack
            .iter()
            .rev()
            .any(|params| params.contains(name))
    }

    fn push_params(&mut self, params: &FormalParameters<'a>) {
        let mut names = HashSet::new();
        for item in &params.items {
            for_each_bound_name(&item.pattern, &mut |name| {
                names.insert(name);
            });
        }
        if let Some(rest) = &params.rest {
            for_each_bound_name(&rest.rest.argument, &mut |name| {
                names.insert(name);
            });
        }
        self.param_stack.push(names);
    }
}

impl<'a> Visit<'a> for ReassignedNames<'a> {
    fn visit_binding_identifier(&mut self, id: &oxc_ast::ast::BindingIdentifier<'a>) {
        if matches!(id.name.as_str(), "String" | "Number" | "Boolean") {
            self.shadowed_conversions.insert(id.name.as_str());
        }
    }

    fn visit_function(&mut self, function: &Function<'a>, flags: ScopeFlags) {
        self.push_params(&function.params);
        walk::walk_function(self, function, flags);
        self.param_stack.pop();
    }

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        self.push_params(&arrow.params);
        walk::walk_arrow_function_expression(self, arrow);
        self.param_stack.pop();
    }

    fn visit_await_expression(&mut self, expr: &oxc_ast::ast::AwaitExpression<'a>) {
        self.awaited = true;
        walk::walk_await_expression(self, expr);
    }

    fn visit_call_expression(&mut self, call: &super::CallExpression<'a>) {
        for expr in call.arguments.iter().filter_map(|arg| arg.as_expression()) {
            if self.projections >= 2 || (self.member_write && self.read_argument) {
                break;
            }
            let expr = super::unwrap_ts_wrappers(expr);
            self.read_argument |= !expr.is_literal();
            let projected = expr.is_identifier_reference() || expr.is_member_expression();
            self.projections += u8::from(projected);
        }
        walk::walk_call_expression(self, call);
    }

    fn visit_assignment_target(&mut self, target: &AssignmentTarget<'a>) {
        self.member_write |= target.as_member_expression().is_some();
        let mut assigned = Vec::new();
        for_each_assigned_name(target, &mut |name| assigned.push(name));
        for name in assigned {
            if self.records_name(name) {
                self.names.insert(name);
            }
        }
        walk::walk_assignment_target(self, target);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let mut rebound = Vec::new();
        for declarator in &declaration.declarations {
            record_declarator_reassignment(declaration.kind, declarator, &mut |name| {
                rebound.push(name);
            });
        }
        for name in rebound {
            if self.records_name(name) {
                self.names.insert(name);
            }
        }
        walk::walk_variable_declaration(self, declaration);
    }

    /// A declaration-form loop target (`for (const build of providers) {}`)
    /// binds a fresh value from the iterable on every iteration, exactly
    /// like the non-declaration form `for (build of providers)` already
    /// caught via `visit_assignment_target` — but its `VariableDeclarator`
    /// has no initializer, so `visit_variable_declaration`'s per-declarator
    /// pass above never sees it.
    ///
    /// Only a `var` target counts as a global reassignment here: `var` is
    /// function-scoped, so it really does leak the loop's last-iterated
    /// value to a same-named top-level helper everywhere else in the
    /// function, including after the loop. A `let`/`const` target is
    /// lexically scoped to the loop itself — `for (const build of …) {}`
    /// does not rebind an outer top-level `function build() {}` for a call
    /// made after the loop, so marking it globally reassigned here would be
    /// a false positive. `ScopeVisitor::visit_for_of_statement`/
    /// `visit_for_in_statement` separately push a scope and bind the
    /// declared target there for every kind (`var` included), so a call
    /// made *inside* the loop body still resolves against the loop-scoped
    /// value via `shadowed_locally` rather than the stale top-level body —
    /// this method only governs whether the name counts as reassigned
    /// outside the loop.
    fn visit_for_statement_left(&mut self, it: &ForStatementLeft<'a>) {
        if let ForStatementLeft::VariableDeclaration(declaration) = it {
            if declaration.kind == VariableDeclarationKind::Var {
                let mut rebound = Vec::new();
                for declarator in &declaration.declarations {
                    for_each_bound_name(&declarator.id, &mut |name| rebound.push(name));
                }
                for name in rebound {
                    if self.records_name(name) {
                        self.names.insert(name);
                    }
                }
            }
        }
        walk::walk_for_statement_left(self, it);
    }

    /// `build++`/`build--` writes through `UpdateExpression.argument`, a
    /// `SimpleAssignmentTarget` — a separate node type from the
    /// `AssignmentTarget` `visit_assignment_target` above already catches,
    /// reached through its own visitor method.
    /// Only the identifier form is a same-file-helper-name rebinding; a
    /// member update changes a property, leaving the binding intact.
    fn visit_update_expression(&mut self, it: &UpdateExpression<'a>) {
        if let SimpleAssignmentTarget::AssignmentTargetIdentifier(ident) = &it.argument {
            if self.records_name(ident.name.as_str()) {
                self.names.insert(ident.name.as_str());
            }
        }
        walk::walk_update_expression(self, it);
    }
}
