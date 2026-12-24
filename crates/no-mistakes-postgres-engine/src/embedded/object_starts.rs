//! How the argument of a call starts, as far as it is written in this file: the
//! `text` of an object query, `{ text, values }`, and the arms of a choice. It is
//! for queries that were not read.

use crate::fx::FxHashMap;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    Argument, AssignmentExpression, AssignmentTarget, BinaryOperator, BindingIdentifier,
    CallExpression, Expression, Program, VariableDeclaration,
};
use oxc_ast_visit::{walk, Visit};
use oxc_syntax::scope::{ScopeFlags, ScopeId};
use std::cell::Cell;
use std::collections::BTreeMap;

/// What a name holds. A value that is not read off a constant is `Unknown`.
enum Value {
    Text(String),
    Object(String),
    Unknown,
}

/// What is written about the start of one call's query.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct KnownStart {
    /// The `text` of an object query: the start of the whole query.
    pub object: Option<String>,
    /// The written arms of a choice. Other arms may not be written here.
    pub arms: Vec<String>,
}

#[derive(Default)]
struct Starts {
    scopes: Vec<FxHashMap<String, Value>>,
    found: BTreeMap<(u32, u32), KnownStart>,
}

/// What is known about the first argument of each call, keyed by the call span.
pub(super) fn collect(program: &Program<'_>) -> BTreeMap<(u32, u32), KnownStart> {
    let mut starts = Starts::default();
    starts.visit_program(program);
    starts.found
}

impl Starts {
    fn declare(&mut self, name: &str, value: Value) {
        if let Some(scope) = self.scopes.last_mut() {
            scope.insert(name.to_string(), value);
        }
    }

    fn lookup(&self, name: &str) -> Option<&Value> {
        self.scopes.iter().rev().find_map(|scope| scope.get(name))
    }

    /// A template keeps a marker for each value that is not a constant.
    fn text(&self, expression: &Expression<'_>) -> Option<String> {
        match unwrap_ts_wrappers(expression) {
            Expression::StringLiteral(literal) => {
                Some(no_mistakes_ts_facts::ast::js_literal(literal).into_owned())
            }
            Expression::TemplateLiteral(template) => {
                let mut out = String::new();
                for (index, quasi) in template.quasis.iter().enumerate() {
                    out.push_str(&super::tags::quasi_text(quasi, false));
                    if let Some(value) = template.expressions.get(index) {
                        out.push_str(&self.piece(value, index + 1));
                    }
                }
                Some(out)
            }
            Expression::BinaryExpression(sum) if sum.operator == BinaryOperator::Addition => {
                Some(self.piece(&sum.left, 0) + &self.piece(&sum.right, 0))
            }
            Expression::Identifier(name) => match self.lookup(name.name.as_str()) {
                Some(Value::Text(text)) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn piece(&self, expression: &Expression<'_>, index: usize) -> String {
        self.text(expression)
            .unwrap_or_else(|| format!("sql_placeholder_{index}"))
    }

    fn object(&self, expression: &Expression<'_>) -> Option<String> {
        match unwrap_ts_wrappers(expression) {
            Expression::ObjectExpression(object) => self.text(super::unproven::text_of(object)?),
            Expression::Identifier(name) => match self.lookup(name.name.as_str()) {
                Some(Value::Object(text)) => Some(text.clone()),
                _ => None,
            },
            _ => None,
        }
    }

    fn arms(&self, expression: &Expression<'_>, out: &mut Vec<String>) {
        match unwrap_ts_wrappers(expression) {
            Expression::ConditionalExpression(choice) => {
                self.arms(&choice.consequent, out);
                self.arms(&choice.alternate, out);
            }
            arm => out.extend(self.object(arm).or_else(|| self.text(arm))),
        }
    }
}

impl<'a> Visit<'a> for Starts {
    fn enter_scope(&mut self, _: ScopeFlags, _: &Cell<Option<ScopeId>>) {
        self.scopes.push(FxHashMap::default());
    }

    fn leave_scope(&mut self) {
        self.scopes.pop();
    }

    fn visit_binding_identifier(&mut self, identifier: &BindingIdentifier<'a>) {
        self.declare(identifier.name.as_str(), Value::Unknown);
    }

    fn visit_variable_declaration(&mut self, declaration: &VariableDeclaration<'a>) {
        walk::walk_variable_declaration(self, declaration);
        if !declaration.kind.is_const() {
            return;
        }
        for declarator in &declaration.declarations {
            let (Some(name), Some(init)) =
                (declarator.id.get_binding_identifier(), &declarator.init)
            else {
                continue;
            };
            if let Some(text) = self.object(init) {
                self.declare(name.name.as_str(), Value::Object(text));
            } else if let Some(text) = self.text(init) {
                self.declare(name.name.as_str(), Value::Text(text));
            }
        }
    }

    /// A written member may replace the `text` of a constant object.
    fn visit_assignment_expression(&mut self, assignment: &AssignmentExpression<'a>) {
        walk::walk_assignment_expression(self, assignment);
        let object = match &assignment.left {
            AssignmentTarget::StaticMemberExpression(member) => &member.object,
            AssignmentTarget::ComputedMemberExpression(member) => &member.object,
            _ => return,
        };
        let Expression::Identifier(name) = unwrap_ts_wrappers(object) else {
            return;
        };
        let name = name.name.as_str();
        let scope = self.scopes.iter_mut().rev().find(|s| s.contains_key(name));
        if let Some(value) = scope.and_then(|scope| scope.get_mut(name)) {
            *value = Value::Unknown;
        }
    }

    fn visit_call_expression(&mut self, call: &CallExpression<'a>) {
        walk::walk_call_expression(self, call);
        let Some(argument) = call.arguments.first().and_then(Argument::as_expression) else {
            return;
        };
        let mut start = KnownStart {
            object: self.object(argument),
            arms: Vec::new(),
        };
        if matches!(
            unwrap_ts_wrappers(argument),
            Expression::ConditionalExpression(_)
        ) {
            self.arms(argument, &mut start.arms);
        }
        if start != KnownStart::default() {
            self.found.insert((call.span.start, call.span.end), start);
        }
    }
}
