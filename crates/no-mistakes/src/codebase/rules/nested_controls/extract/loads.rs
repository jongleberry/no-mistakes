//! Named and bare loads through `import()` and `require()`.

use super::facts::Loaded;
use super::Collector;
use crate::ast::{js_literal, property_key_name};
use oxc_ast::ast::{
    Argument, BindingPattern, CallExpression, Expression, FunctionBody, StaticMemberExpression,
    VariableDeclarator,
};
use oxc_ast_visit::{walk, Visit};

impl Collector<'_, '_, '_> {
    pub(super) fn load_bare(&mut self, span_start: u32, source: &Expression<'_>) {
        if !self.loaded_spans.insert(span_start) {
            return;
        }
        if let Some(specifier) = import_specifier(source) {
            self.facts.loaded.push(Loaded {
                specifier,
                names: Vec::new(),
            });
        }
    }

    /// `const { A, B: C } = require("spec")`
    pub(super) fn record_require_declarator(&mut self, declarator: &VariableDeclarator<'_>) {
        let Some(init) = declarator.init.as_ref().map(Expression::get_inner_expression) else {
            return;
        };
        let Expression::CallExpression(call) = init else {
            return;
        };
        let Some(specifier) = require_specifier(call) else {
            return;
        };
        self.loaded_spans.insert(call.span.start);
        let names = pattern_keys(&declarator.id);
        self.facts.loaded.push(Loaded { specifier, names });
    }

    /// `require("spec").Button`
    pub(super) fn record_require_member(&mut self, member: &StaticMemberExpression<'_>) -> bool {
        let Expression::CallExpression(call) = member.object.get_inner_expression() else {
            return false;
        };
        let Some(specifier) = require_specifier(call) else {
            return false;
        };
        self.loaded_spans.insert(call.span.start);
        self.facts.loaded.push(Loaded {
            specifier,
            names: vec![member.property.name.to_string()],
        });
        true
    }

    /// `import("spec").then(m => m.Button)` or `.then(({ Button }) => ...)`
    pub(super) fn record_dynamic_then(&mut self, call: &CallExpression<'_>) {
        let Expression::StaticMemberExpression(member) = call.callee.get_inner_expression() else {
            return;
        };
        if member.property.name != "then" {
            return;
        }
        let Expression::ImportExpression(import) = member.object.get_inner_expression() else {
            return;
        };
        let Some(specifier) = import_specifier(&import.source) else {
            return;
        };
        self.loaded_spans.insert(import.span.start);
        let names = call
            .arguments
            .first()
            .and_then(Argument::as_expression)
            .map(callback_picked_names)
            .unwrap_or_default();
        self.facts.loaded.push(Loaded { specifier, names });
    }
}

pub(super) fn require_specifier(call: &CallExpression<'_>) -> Option<String> {
    if !matches!(&call.callee, Expression::Identifier(callee) if callee.name == "require") {
        return None;
    }
    import_specifier(call.arguments.first()?.as_expression()?)
}

fn import_specifier(source: &Expression<'_>) -> Option<String> {
    match source.get_inner_expression() {
        Expression::StringLiteral(source) => Some(js_literal(source).into_owned()),
        _ => None,
    }
}

fn pattern_keys(pattern: &BindingPattern<'_>) -> Vec<String> {
    let BindingPattern::ObjectPattern(object) = pattern else {
        return Vec::new();
    };
    object
        .properties
        .iter()
        .filter_map(|prop| property_key_name(&prop.key).map(|name| name.into_owned()))
        .collect()
}

fn callback_picked_names(expr: &Expression<'_>) -> Vec<String> {
    match expr.get_inner_expression() {
        Expression::ArrowFunctionExpression(func) => {
            let Some(param) = func.params.items.first() else {
                return Vec::new();
            };
            let mut names = pattern_keys(&param.pattern);
            if let BindingPattern::BindingIdentifier(id) = &param.pattern {
                let mut picker = PickVisitor {
                    param: id.name.as_str(),
                    names: &mut names,
                };
                match &func.body {
                    oxc_ast::ast::ArrowFunctionBody::FunctionBody(body) => {
                        picker.visit_function_body(body);
                    }
                    expr => {
                        if let Some(expr) = expr.as_expression() {
                            picker.visit_expression(expr);
                        }
                    }
                }
            }
            names
        }
        Expression::FunctionExpression(func) => {
            let Some(param) = func.params.items.first() else {
                return Vec::new();
            };
            let mut names = pattern_keys(&param.pattern);
            if let (BindingPattern::BindingIdentifier(id), Some(body)) =
                (&param.pattern, func.body.as_deref())
            {
                let mut picker = PickVisitor {
                    param: id.name.as_str(),
                    names: &mut names,
                };
                picker.visit_function_body(body as &FunctionBody<'_>);
            }
            names
        }
        _ => Vec::new(),
    }
}

struct PickVisitor<'a> {
    param: &'a str,
    names: &'a mut Vec<String>,
}

impl<'a> Visit<'a> for PickVisitor<'_> {
    fn visit_static_member_expression(&mut self, member: &StaticMemberExpression<'a>) {
        if matches!(&member.object, Expression::Identifier(id) if id.name == self.param) {
            self.names.push(member.property.name.to_string());
            return;
        }
        walk::walk_static_member_expression(self, member);
    }
}
