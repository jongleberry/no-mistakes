use super::project_base::stable_symbol;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, Statement};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Clone, PartialEq, Eq)]
pub enum SuiteOptions {
    Imported(String),
    Promise(Box<SuiteOptions>),
    Awaited(Box<SuiteOptions>),
    Combined {
        parts: Vec<SuiteOptions>,
        conditional: bool,
    },
    Factory(String),
    Fallback(Box<SuiteOptions>, Box<SuiteOptions>, bool),
    Nullish,
    False,
    Base(String),
    InitialBase(String),
    Inherit,
    Replace,
    Unknown,
    Unreadable(Option<String>),
    Ambiguous,
}

use SuiteOptions::{Base, Factory, Inherit, Replace, Unknown};

mod combine;
use combine::combine;
mod factory;
pub(super) mod keys;
use factory::literal;
pub use factory::{factory_options, function_options, KeyStatus};

#[derive(Default)]
pub(super) struct Computed {
    pub(super) devices: Vec<SymbolId>,
    functions: FxHashMap<SymbolId, SuiteOptions>,
    values: FxHashMap<SymbolId, SuiteOptions>,
    key_values: FxHashMap<SymbolId, bool>,
    roots: FxHashMap<SymbolId, SymbolId>,
    written: FxHashSet<SymbolId>,
}

fn key_status<'s>(
    values: &'s FxHashMap<SymbolId, bool>,
    devices: &'s [SymbolId],
    scope: &'s Scoping,
) -> impl Fn(&Expression<'_>, bool) -> Option<bool> + 's {
    move |value, preset| {
        if preset {
            stable_symbol(value, scope).map(|id| devices.contains(&id))
        } else {
            keys::status(values, value, scope)
        }
    }
}

impl Computed {
    // Function declarations are hoisted, including inside a describe callback.
    pub(super) fn declarations(&mut self, statements: &[Statement<'_>], scope: &Scoping) {
        keys::declare(&mut self.key_values, statements, scope);
        let status = key_status(&self.key_values, &self.devices, scope);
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
                let options = function_options(f, &status);
                self.functions.insert(id, options);
            }
        }
    }

    pub(super) fn remember(&mut self, id: SymbolId, value: &Expression<'_>, scope: &Scoping) {
        if let Some(source) = stable_symbol(value, scope) {
            self.roots.insert(id, self.root(source));
        }
        if !scope.symbol_flags(id).is_const_variable() {
            if self.options(value, scope).is_some() {
                self.values.insert(id, Unknown);
            }
            return;
        }
        let status = key_status(&self.key_values, &self.devices, scope);
        if let Some(options) = factory_options(value, &status) {
            self.functions.insert(id, options);
        } else if let Some(options) = self.options(value, scope) {
            self.values.insert(id, options);
        }
    }

    fn root(&self, id: SymbolId) -> SymbolId {
        self.roots.get(&id).copied().unwrap_or(id)
    }

    pub(super) fn write(&mut self, id: SymbolId) {
        self.written.insert(self.root(id));
    }

    pub(super) fn safe_key(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        keys::status(&self.key_values, value, scope) == Some(true)
    }

    pub(super) fn options(&self, value: &Expression<'_>, scope: &Scoping) -> Option<SuiteOptions> {
        match value.get_inner_expression() {
            Expression::AwaitExpression(expr) => {
                let result = self.branch(&expr.argument, scope);
                Some(SuiteOptions::Awaited(Box::new(result)))
            }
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
                let status = key_status(&self.key_values, &self.devices, scope);
                Some(factory::object_options(obj, &status, |arg| {
                    self.branch(arg, scope)
                }))
            }
            Expression::ConditionalExpression(c) => {
                let left = self.branch(&c.consequent, scope);
                let right = self.branch(&c.alternate, scope);
                Some(if left == right {
                    left
                } else {
                    combine(left, right, true)
                })
            }
            Expression::Identifier(id) => {
                // Mutable initializers only store Unknown, even after a write.
                let symbol = scope.get_reference(id.reference_id.get()?).symbol_id()?;
                if scope.symbol_flags(symbol).is_import() {
                    return Some(SuiteOptions::Imported(
                        scope.symbol_name(symbol).to_string(),
                    ));
                }
                if self.written.contains(&self.root(symbol)) {
                    return Some(Unknown);
                }
                self.values.get(&symbol).cloned()
            }
            Expression::ComputedMemberExpression(m)
                if stable_symbol(&m.object, scope).is_some_and(|id| self.devices.contains(&id)) =>
            {
                Some(Inherit)
            }
            Expression::ComputedMemberExpression(_) => Some(SuiteOptions::Unreadable(None)),
            Expression::StaticMemberExpression(_) => Some(Unknown),
            Expression::LogicalExpression(expr) => {
                let left = if expr.operator == oxc_ast::ast::LogicalOperator::And {
                    // A falsy guard supplies no options.
                    Inherit
                } else {
                    self.branch(&expr.left, scope)
                };
                // Imported factories can return null or false. Decide whether
                // the fallback runs only once the return value is linked.
                if expr.operator != oxc_ast::ast::LogicalOperator::And {
                    match left {
                        Base(_) | Replace => return Some(left),
                        Factory(_) | SuiteOptions::False | SuiteOptions::Nullish => {
                            return Some(SuiteOptions::Fallback(
                                Box::new(left),
                                Box::new(self.branch(&expr.right, scope)),
                                expr.operator == oxc_ast::ast::LogicalOperator::Or,
                            ));
                        }
                        _ => {}
                    }
                }
                Some(combine(left, self.branch(&expr.right, scope), true))
            }
            _ => None,
        }
    }

    fn branch(&self, value: &Expression<'_>, scope: &Scoping) -> SuiteOptions {
        self.options(value, scope).unwrap_or_else(|| {
            let status = key_status(&self.key_values, &self.devices, scope);
            literal(value, &status)
        })
    }
}
