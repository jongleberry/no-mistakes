//! The part of a class where `this` is the instance: methods and the arrows inside them.
//! A nested `function`, object method or class has its own `this`, so the walk stops there.

use super::extract_held_client_fields::{parameter_name, HeldFieldCall, HeldFieldWrite};
use super::ImportCollector;
use crate::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    ArrowFunctionExpression, AssignmentExpression, AssignmentTarget, BindingIdentifier,
    BlockStatement, CallExpression, Class, Expression, Function, VariableDeclaration,
    VariableDeclarationKind, VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::ScopeFlags;

pub(super) struct Members<'c> {
    pub(super) collector: &'c mut ImportCollector,
    class: u32,
    constructor: bool,
    owner: u32,
    in_const: bool,
    /// Local names in scope: the field that a `const` copies, or `None` for any other.
    aliases: Vec<(String, Option<String>)>,
    /// Constructor parameters and their declared types.
    pub(super) parameters: Vec<(String, Option<String>)>,
}

impl<'c> Members<'c> {
    pub(super) fn new(collector: &'c mut ImportCollector, class: u32, constructor: bool) -> Self {
        Self {
            collector,
            class,
            constructor,
            owner: class,
            in_const: false,
            aliases: Vec::new(),
            parameters: Vec::new(),
        }
    }

    pub(super) fn method(&mut self, function: &Function<'_>) {
        self.owner = function.span.start;
        walk::walk_function(self, function, ScopeFlags::Function);
    }

    /// The field that `expression` reads from this instance, directly or through a `const`.
    fn field(&self, expression: &Expression<'_>) -> Option<String> {
        match unwrap_ts_wrappers(expression) {
            Expression::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            Expression::PrivateFieldExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            Expression::Identifier(identifier) => self
                .aliases
                .iter()
                .rev()
                .find(|(name, _)| name == identifier.name.as_str())
                .and_then(|(_, field)| field.clone()),
            _ => None,
        }
    }

    fn assigned(&mut self, name: String, offset: u32, value: &Expression<'_>) {
        let value = unwrap_ts_wrappers(value);
        if self.constructor {
            let parameter = match value {
                Expression::Identifier(identifier) => self
                    .parameters
                    .iter()
                    .find(|(param, _)| param == identifier.name.as_str()),
                _ => None,
            };
            match parameter {
                Some((_, type_name)) => {
                    let type_name = type_name.clone();
                    self.collector.note_field(self.class, name, type_name, None);
                }
                None => self
                    .collector
                    .note_field(self.class, name, None, Some(value)),
            }
            return;
        }
        if matches!(value, Expression::NewExpression(_)) {
            self.collector
                .note_field(self.class, name.clone(), None, Some(value));
        }
        self.collector
            .value_flow
            .held_client
            .class
            .writes
            .push(HeldFieldWrite {
                owner: self.owner,
                class: self.class,
                name,
                offset,
            });
    }
}

impl<'a> Visit<'a> for Members<'_> {
    fn visit_function(&mut self, _: &Function<'a>, _: ScopeFlags) {}
    fn visit_class(&mut self, _: &Class<'a>) {}

    fn visit_arrow_function_expression(&mut self, arrow: &ArrowFunctionExpression<'a>) {
        let (owner, aliases) = (self.owner, self.aliases.len());
        self.owner = arrow.span.start;
        walk::walk_arrow_function_expression(self, arrow);
        self.owner = owner;
        self.aliases.truncate(aliases);
    }

    fn visit_block_statement(&mut self, block: &BlockStatement<'a>) {
        let aliases = self.aliases.len();
        walk::walk_block_statement(self, block);
        self.aliases.truncate(aliases);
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

    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        let field = match &assignment.left {
            AssignmentTarget::StaticMemberExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(member.property.name.to_string())
            }
            AssignmentTarget::PrivateFieldExpression(member)
                if matches!(member.object, Expression::ThisExpression(_)) =>
            {
                Some(format!("#{}", member.field.name))
            }
            _ => None,
        };
        walk::walk_assignment_expression(self, assignment);
        if let Some(field) = field {
            self.assigned(field, assignment.span.start, &assignment.right);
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
        walk::walk_call_expression(self, call);
    }
}
