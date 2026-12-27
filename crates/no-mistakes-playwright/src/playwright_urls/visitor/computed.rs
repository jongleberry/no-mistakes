use super::project_base::stable_symbol;
use oxc_ast::ast::{Expression, Function, FunctionBody, ObjectPropertyKind, Statement};
use oxc_semantic::{Scoping, SymbolId};
use std::collections::HashMap;

#[derive(Clone, PartialEq, Eq)]
pub enum SuiteOptions {
    Imported(String),
    Factory(String),
    Base(String),
    Inherit,
    Replace,
    Unknown,
}

use SuiteOptions::{Base, Factory, Inherit, Replace, Unknown};

fn literal(value: &Expression<'_>) -> SuiteOptions {
    let Expression::ObjectExpression(object) = value.get_inner_expression() else {
        return Unknown;
    };
    let mut result = Inherit;
    for entry in &object.properties {
        let ObjectPropertyKind::ObjectProperty(prop) = entry else {
            result = Unknown;
            continue;
        };
        let Some(key) = no_mistakes_ts_facts::syntax_helpers::static_property_key_name(&prop.key)
        else {
            result = Unknown;
            continue;
        };
        if key == "baseURL" {
            result = match prop.value.get_inner_expression() {
                Expression::StringLiteral(s) => {
                    s.value.as_str().map_or(Unknown, |s| Base(s.to_owned()))
                }
                _ => Unknown,
            };
        } else if crate::playwright_urls::overrides_project_page(&key) {
            return Replace;
        }
    }
    result
}

fn returned(body: &FunctionBody<'_>) -> SuiteOptions {
    match body.statements.as_slice() {
        [Statement::ReturnStatement(ret)] => ret.argument.as_ref().map_or(Unknown, literal),
        _ => Unknown,
    }
}

pub fn function_options(function: &Function<'_>) -> SuiteOptions {
    if function.r#async || function.generator {
        return Unknown;
    }
    function.body.as_deref().map_or(Unknown, returned)
}

pub fn factory_options(value: &Expression<'_>) -> Option<SuiteOptions> {
    match value.get_inner_expression() {
        Expression::FunctionExpression(f) => Some(function_options(f)),
        Expression::ArrowFunctionExpression(f) if !f.r#async => Some(
            f.get_expression()
                .map_or_else(|| f.get_function_body().map_or(Unknown, returned), literal),
        ),
        _ => None,
    }
}

#[derive(Default)]
pub(super) struct Computed {
    functions: HashMap<SymbolId, SuiteOptions>,
    values: HashMap<SymbolId, SuiteOptions>,
}

impl Computed {
    // Function declarations are hoisted, including inside a describe callback.
    pub(super) fn declarations(&mut self, statements: &[Statement<'_>]) {
        for stmt in statements {
            let f = match stmt {
                Statement::FunctionDeclaration(f) => f,
                Statement::ExportDeclaration(export) => {
                    let oxc_ast::ast::Declaration::FunctionDeclaration(f) = &export.declaration
                    else {
                        continue;
                    };
                    f
                }
                _ => continue,
            };
            if let Some(id) = f.id.as_ref().and_then(|id| id.symbol_id.get()) {
                self.functions.insert(id, function_options(f));
            }
        }
    }

    pub(super) fn remember(&mut self, id: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        if !scope.symbol_flags(id).is_const_variable() {
            return;
        }
        if let Some(options) = factory_options(value) {
            self.functions.insert(id, options);
        } else if let Some(options) = self.options(value, scope) {
            self.values.insert(id, options);
        }
    }

    pub(super) fn options(&self, value: &Expression<'_>, scope: &Scoping) -> Option<SuiteOptions> {
        match value.get_inner_expression() {
            Expression::CallExpression(call) => {
                let Some(id) = stable_symbol(&call.callee, scope) else {
                    return Some(Unknown);
                };
                if scope.symbol_flags(id).is_import() {
                    return Some(Factory(scope.symbol_name(id).to_string()));
                }
                Some(self.functions.get(&id).cloned().unwrap_or(Unknown))
            }
            Expression::ObjectExpression(obj) => {
                let mut result = None;
                let mut mixed = false;
                for prop in &obj.properties {
                    match prop {
                        ObjectPropertyKind::SpreadProperty(spread) => {
                            let options = self.options(&spread.argument, scope);
                            mixed |= result.is_some() || options.is_none();
                            result = options.or(result);
                        }
                        ObjectPropertyKind::ObjectProperty(prop) => {
                            mixed |=
                                no_mistakes_ts_facts::syntax_helpers::static_property_key_name(
                                    &prop.key,
                                )
                                .as_deref()
                                .is_none_or(crate::playwright_urls::overrides_project_page);
                        }
                        _ => mixed = true,
                    }
                }
                result.map(|options| if mixed { Unknown } else { options })
            }
            Expression::ConditionalExpression(c) => {
                let left = self.options(&c.consequent, scope);
                let right = self.options(&c.alternate, scope);
                if left == right {
                    left
                } else {
                    Some(Unknown)
                }
            }
            _ => self.values.get(&stable_symbol(value, scope)?).cloned(),
        }
    }
}
