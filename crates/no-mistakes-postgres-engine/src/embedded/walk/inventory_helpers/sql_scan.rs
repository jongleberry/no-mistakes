//! Which summary each binding and write of a file adds to its name.

use super::sql_class::{class_key, static_side};
use super::sql_summary::{SqlNames, SqlSummary};
use super::sql_text::summarize;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{
    AssignmentExpression, AssignmentOperator, AssignmentTarget, BindingPattern, CallExpression,
    Class, Expression, ForStatementLeft, IdentifierReference, TSEnumDeclaration,
    VariableDeclaration,
};
use oxc_ast_visit::Visit;

fn summary_of(expr: &Expression<'_>) -> SqlSummary {
    let mut out = SqlSummary::default();
    summarize(expr, &mut out);
    out
}

#[derive(Default)]
struct Names(Vec<String>);

impl<'a> Visit<'a> for Names {
    fn visit_identifier_reference(&mut self, id: &IdentifierReference<'a>) {
        self.0.push(id.name.to_string());
    }
}

impl SqlNames {
    pub(super) fn bind(&mut self, name: &str, summary: &SqlSummary) {
        self.summaries
            .entry(name.to_owned())
            .or_default()
            .join(summary);
    }

    /// Every name of a pattern takes the value's answer, plus its defaults.
    pub(super) fn pattern(&mut self, pattern: &BindingPattern<'_>, value: &SqlSummary) {
        match pattern {
            BindingPattern::BindingIdentifier(id) => self.bind(&id.name, value),
            BindingPattern::AssignmentPattern(default) => {
                let mut value = value.clone();
                value.join(&summary_of(&default.right));
                self.pattern(&default.left, &value);
            }
            // Taking a value apart reads its properties.
            BindingPattern::ObjectPattern(object) => {
                let mut value = value.clone();
                value.read_property("");
                for property in &object.properties {
                    self.pattern(&property.value, &value);
                }
                if let Some(rest) = &object.rest {
                    self.pattern(&rest.argument, &value);
                }
            }
            BindingPattern::ArrayPattern(array) => {
                for element in array
                    .elements
                    .iter()
                    .filter_map(|element| element.as_binding_pattern())
                {
                    self.pattern(element, value);
                }
                if let Some(rest) = &array.rest {
                    self.pattern(&rest.argument, value);
                }
            }
        }
    }

    pub(super) fn declaration(&mut self, declaration: &VariableDeclaration<'_>) {
        for declarator in &declaration.declarations {
            let mut value = declarator.init.as_ref().map(summary_of).unwrap_or_default();
            // An ambient value is written where the scan does not look.
            value.possible |= declaration.declare;
            self.pattern(&declarator.id, &value);
        }
    }

    /// `for (const x of xs)` and `for (x in xs)`.
    pub(super) fn loop_value(&mut self, left: &ForStatementLeft<'_>, right: &Expression<'_>) {
        let value = summary_of(right);
        match left {
            ForStatementLeft::VariableDeclaration(declaration) => {
                for declarator in &declaration.declarations {
                    self.pattern(&declarator.id, &value);
                }
            }
            other => {
                if let Some(target) = other.as_assignment_target() {
                    self.target(target, &value);
                }
            }
        }
    }

    pub(super) fn assignment(&mut self, assignment: &AssignmentExpression<'_>) {
        let mut value = summary_of(&assignment.right);
        // `sql += ' x'` appends a part, which is no lone word.
        if assignment.operator == AssignmentOperator::Addition {
            value.possible |= matches!(
                &assignment.right,
                Expression::StringLiteral(text)
                    if text.value.as_str().is_none_or(|t| t.contains(char::is_whitespace))
            );
        }
        self.target(&assignment.left, &value);
    }

    fn target(&mut self, target: &AssignmentTarget<'_>, value: &SqlSummary) {
        if let Some(member) = target.as_member_expression() {
            self.written(member.object(), value);
            return;
        }
        if let Some(name) = target.get_identifier_name() {
            self.bind(name, value);
            return;
        }
        // A destructuring write: every name in it may take any part of the value.
        let mut names = Names::default();
        names.visit_assignment_target(target);
        for name in names.0 {
            self.bind(&name, value);
        }
    }

    /// A write below a name, such as `a.b.c = value`, counts for `a`.
    fn written(&mut self, object: &Expression<'_>, value: &SqlSummary) {
        let object = unwrap_ts_wrappers(object);
        if let Some(member) = object.as_member_expression() {
            self.written(member.object(), value);
        } else if let Expression::Identifier(id) = object {
            self.bind(&id.name, value);
        }
    }

    /// Calls that put their arguments into a value the file already holds.
    pub(super) fn mutation(&mut self, call: &CallExpression<'_>) {
        let Some(member) = call.callee.as_member_expression() else {
            return;
        };
        let (object, skipped) = match (
            member.object(),
            member.static_property_name().and_then(|name| name.as_str()),
        ) {
            (object, Some("push" | "unshift" | "splice")) => (object, 0),
            (Expression::Identifier(id), Some("assign")) if id.name == "Object" => {
                let Some(target) = call.arguments.first().and_then(|a| a.as_expression()) else {
                    return;
                };
                (target, 1)
            }
            _ => return,
        };
        let mut value = SqlSummary::default();
        for argument in call.arguments.iter().skip(skipped) {
            if let Some(expr) = argument.as_expression() {
                summarize(expr, &mut value);
            }
        }
        self.written(object, &value);
    }

    pub(super) fn class(&mut self, class: &Class<'_>) {
        let statics = static_side(class);
        let id = class.id.as_ref().map(|id| id.name.to_string());
        for name in id.into_iter().chain([class_key(class)]) {
            self.bind(&name, &SqlSummary::default());
            self.statics.entry(name).or_default().join(&statics);
        }
    }

    pub(super) fn enumeration(&mut self, declaration: &TSEnumDeclaration<'_>) {
        let mut value = SqlSummary::default();
        for member in &declaration.body.members {
            if let Some(init) = &member.initializer {
                summarize(init, &mut value);
            }
        }
        value.possible |= declaration.declare;
        self.bind(&declaration.id.name, &value);
    }
}
