//! The part of a class where `this` is the instance: methods and the arrows inside them.
//! A nested `function`, object method or class has its own `this`, so the walk stops there.

use super::extract_held_client_field_writes::MethodWrites;
use super::{parameter_name, HeldFieldCall, HeldFieldRead};
use crate::extract::ImportCollector;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, BindingIdentifier, BlockStatement,
    CallExpression, Class, Expression, Function, IfStatement, SimpleAssignmentTarget,
    VariableDeclaration, VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

#[path = "extract_held_client_field_guards.rs"]
mod extract_held_client_field_guards;

pub(super) struct Members<'c> {
    pub(super) collector: &'c mut ImportCollector,
    class: u32,
    constructor: bool,
    in_const: bool,
    /// Local names in scope: the field that a `const` copies, or `None` for any other.
    aliases: Vec<(String, Option<HeldFieldRead>)>,
    found: MethodWrites,
    /// Fields on the left side of the assignment being walked.
    targets: Vec<String>,
    /// Fields that the surrounding `if` tests found empty.
    empty: Vec<String>,
    /// Constructor parameters and their declared types.
    pub(super) parameters: Vec<(String, Option<String>)>,
}

impl<'c> Members<'c> {
    pub(super) fn new(collector: &'c mut ImportCollector, class: u32, constructor: bool) -> Self {
        Self {
            collector,
            class,
            constructor,
            in_const: false,
            aliases: Vec::new(),
            found: MethodWrites::default(),
            targets: Vec::new(),
            empty: Vec::new(),
            parameters: Vec::new(),
        }
    }

    pub(super) fn method(&mut self, function: &Function<'_>) {
        walk::walk_function(self, function, ScopeFlags::Function);
    }

    pub(super) fn finish(self, name: String, until: u32) -> MethodWrites {
        MethodWrites {
            name,
            until,
            ..self.found
        }
    }

    /// `lazy` says that the assignment replaces nothing, so it is no write.
    fn assigned(&mut self, name: String, offset: u32, value: &Expression<'_>, lazy: bool) {
        let value = unwrap_ts_wrappers(value);
        let new = matches!(value, Expression::NewExpression(_));
        if self.constructor {
            match self.parameter_type(value) {
                Some(type_name) => {
                    self.collector
                        .note_field(self.class, name.clone(), type_name, None);
                }
                None if !self.reads_local(value) => {
                    self.collector
                        .note_field(self.class, name.clone(), None, Some(value));
                    // The rule reads any other value as what the field starts with.
                    if !new {
                        return;
                    }
                }
                // Only the declared type of the field can say that this is a pool.
                None => {}
            }
        } else if new {
            self.collector
                .note_field(self.class, name.clone(), None, Some(value));
        }
        if !lazy {
            self.found.writes.push((name, offset));
        }
    }
}

impl<'a> Visit<'a> for Members<'_> {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_class(&mut self, _: &Class<'a>) {}

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let aliases = self.aliases.len();
        walk::walk_arrow_function_expression(self, arrow);
        self.aliases.truncate(aliases);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let aliases = self.aliases.len();
        walk::walk_block_statement(self, block);
        self.aliases.truncate(aliases);
    }

    fn visit_if_statement(&mut self, statement: &IfStatement<'a>) {
        self.visit_expression(&statement.test);
        let known = self.empty.len();
        let mut fields = Vec::new();
        self.empty_when(&statement.test, &mut fields);
        self.empty.append(&mut fields);
        self.visit_statement(&statement.consequent);
        self.empty.truncate(known);
        if let Some(alternate) = &statement.alternate {
            self.visit_statement(alternate);
        }
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.aliases.push((identifier.name.to_string(), None));
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        let in_const = self.in_const;
        self.in_const = declaration.kind == VariableDeclarationKind::Const;
        walk::walk_variable_declaration(self, declaration);
        self.in_const = in_const;
    }

    fn visit_variable_declarator(&mut self, declarator: &VariableDeclarator<'a>) {
        let field = declarator
            .init
            .as_ref()
            .filter(|_| self.in_const)
            .and_then(|init| self.field(init));
        walk::walk_variable_declarator(self, declarator);
        if let (Some(field), Some(name)) = (field, parameter_name(&declarator.id)) {
            self.aliases.push((name, Some(field)));
        }
    }

    fn visit_simple_assignment_target(&mut self, target: &SimpleAssignmentTarget<'a>) {
        self.targets.extend(self.target(target));
        walk::walk_simple_assignment_target(self, target);
    }

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        let outer = std::mem::take(&mut self.targets);
        self.visit_assignment_target(&assignment.left);
        let targets = std::mem::replace(&mut self.targets, outer);
        self.visit_expression(&assignment.right);
        // The right side runs before the write.
        let offset = assignment.span.end;
        let whole = assignment.left.as_simple_assignment_target().is_some();
        for field in targets {
            if whole {
                let lazy = self.lazy(&field, assignment);
                self.assigned(field, offset, &assignment.right, lazy);
            } else {
                self.found.writes.push((field, offset));
            }
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        let receiver = match unwrap_ts_wrappers(&call.callee) {
            Expression::StaticMemberExpression(member) => self.field(&member.object),
            _ => None,
        };
        let arguments: Vec<_> = call
            .arguments
            .iter()
            .enumerate()
            .filter_map(|(index, argument)| Some((index, self.field(argument.as_expression()?)?)))
            .collect();
        if receiver.is_some() || !arguments.is_empty() {
            self.collector.value_flow.held_client.class.calls.insert(
                (call.span.start, call.span.end),
                HeldFieldCall {
                    class: self.class,
                    receiver,
                    arguments,
                },
            );
        }
        if let Some(HeldFieldRead { name, .. }) = self.field(&call.callee) {
            self.found.calls.push((name, call.span.end));
        }
        walk::walk_call_expression(self, call);
    }
}
