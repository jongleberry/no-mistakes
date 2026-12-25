//! The declarations and returned values that belong to one function body.
use super::shape::Value;
use oxc_ast::ast::{BindingPattern, Declaration, Expression, Statement, VariableDeclaration};
use std::collections::HashMap;

pub(super) type Values<'b, 'a> = HashMap<&'b str, Value<'b, 'a>>;

#[derive(Default)]
pub(super) struct Body<'b, 'a> {
    pub(super) values: Values<'b, 'a>,
    /// `None` is a bare `return`.
    pub(super) returned: Vec<Option<&'b Expression<'a>>>,
}

impl<'b, 'a> Body<'b, 'a> {
    /// Nested blocks belong to the function, and nested functions do not.
    pub(super) fn read(&mut self, statement: &'b Statement<'a>) {
        match statement {
            Statement::ReturnStatement(it) => self.returned.push(it.argument.as_ref()),
            Statement::BlockStatement(it) => self.read_all(&it.body),
            Statement::IfStatement(it) => {
                self.read(&it.consequent);
                it.alternate.iter().for_each(|other| self.read(other));
            }
            Statement::ForStatement(it) => self.read(&it.body),
            Statement::ForInStatement(it) => self.read(&it.body),
            Statement::ForOfStatement(it) => self.read(&it.body),
            Statement::WhileStatement(it) => self.read(&it.body),
            Statement::DoWhileStatement(it) => self.read(&it.body),
            Statement::LabeledStatement(it) => self.read(&it.body),
            Statement::SwitchStatement(it) => {
                it.cases
                    .iter()
                    .for_each(|case| self.read_all(&case.consequent));
            }
            Statement::TryStatement(it) => {
                self.read_all(&it.block.body);
                it.handler
                    .iter()
                    .for_each(|it| self.read_all(&it.body.body));
                it.finalizer.iter().for_each(|it| self.read_all(&it.body));
            }
            other => other
                .as_declaration()
                .into_iter()
                .for_each(|it| self.declare(it)),
        }
    }

    pub(super) fn read_all(&mut self, statements: &'b [Statement<'a>]) {
        for statement in statements {
            self.read(statement);
        }
    }

    pub(super) fn declare(&mut self, declaration: &'b Declaration<'a>) {
        match declaration {
            Declaration::FunctionDeclaration(it) if it.body.is_some() => {
                if let Some(id) = &it.id {
                    self.insert(id.name.as_str(), Value::Function(it));
                }
            }
            Declaration::ClassDeclaration(it) => {
                if let Some(id) = &it.id {
                    self.insert(id.name.as_str(), Value::Class(it));
                }
            }
            Declaration::VariableDeclaration(it) => self.variables(it),
            _ => {}
        }
    }

    fn variables(&mut self, vars: &'b VariableDeclaration<'a>) {
        for var in &vars.declarations {
            match (&var.id, &var.init) {
                (BindingPattern::BindingIdentifier(id), Some(init)) if vars.kind.is_const() => {
                    self.insert(id.name.as_str(), Value::Expression(init));
                }
                (pattern, _) => {
                    for id in pattern.get_binding_identifiers() {
                        self.insert(id.name.as_str(), Value::Unread);
                    }
                }
            }
        }
    }

    /// Two blocks can declare the same name, and a reference does not say which.
    pub(super) fn insert(&mut self, name: &'b str, value: Value<'b, 'a>) {
        self.values
            .entry(name)
            .and_modify(|known| *known = Value::Unread)
            .or_insert(value);
    }
}
