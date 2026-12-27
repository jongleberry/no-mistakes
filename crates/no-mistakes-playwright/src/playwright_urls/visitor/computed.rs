use super::project_base::stable_symbol;
use no_mistakes_ts_facts::fx::{FxHashMap, FxHashSet};
use oxc_ast::ast::{Expression, ObjectPropertyKind, Statement};
use oxc_semantic::{Scoping, SymbolId};

#[derive(Clone, PartialEq, Eq)]
pub enum SuiteOptions {
    Imported(String),
    Combined {
        parts: Vec<SuiteOptions>,
        conditional: bool,
    },
    Factory(String),
    Base(String),
    Inherit,
    Replace,
    Unknown,
    Ambiguous,
}

use SuiteOptions::{Base, Factory, Inherit, Replace, Unknown};

mod factory;
mod keys;
use factory::literal;
pub use factory::{factory_options, function_options, KeyStatus};

#[derive(Default)]
pub(super) struct Computed {
    pub(super) devices: Vec<SymbolId>,
    functions: FxHashMap<SymbolId, SuiteOptions>,
    values: FxHashMap<SymbolId, SuiteOptions>,
    key_values: FxHashMap<SymbolId, bool>,
    written: FxHashSet<SymbolId>,
}

fn key_status<'s>(
    values: &'s FxHashMap<SymbolId, bool>,
    scope: &'s Scoping,
) -> impl Fn(&Expression<'_>) -> Option<bool> + 's {
    move |value| keys::status(values, value, scope)
}

impl Computed {
    // Function declarations are hoisted, including inside a describe callback.
    pub(super) fn declarations(&mut self, statements: &[Statement<'_>], scope: &Scoping) {
        keys::declare(&mut self.key_values, statements, scope);
        let status = key_status(&self.key_values, scope);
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
        if !scope.symbol_flags(id).is_const_variable() {
            if self.options(value, scope).is_some() {
                self.values.insert(id, Unknown);
            }
            return;
        }
        let status = key_status(&self.key_values, scope);
        if let Some(options) = factory_options(value, &status) {
            self.functions.insert(id, options);
        } else if let Some(options) = self.options(value, scope) {
            self.values.insert(id, options);
        }
    }

    pub(super) fn write(&mut self, id: SymbolId) {
        self.written.insert(id);
    }

    pub(super) fn safe_key(&self, value: &Expression<'_>, scope: &Scoping) -> bool {
        keys::status(&self.key_values, value, scope) == Some(true)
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
                let mut spreads = obj.properties.iter().filter_map(|prop| {
                    let ObjectPropertyKind::SpreadProperty(spread) = prop else {
                        return None;
                    };
                    Some(self.branch(&spread.argument, scope))
                });
                let Some(first) = spreads.next() else {
                    let status = key_status(&self.key_values, scope);
                    return Some(literal(value, &status));
                };
                Some(spreads.fold(first, |a, b| combine(a, b, false)))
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
                if self.written.contains(&symbol) {
                    return Some(Unknown);
                }
                self.values.get(&symbol).cloned()
            }
            Expression::ComputedMemberExpression(m)
                if stable_symbol(&m.object, scope).is_some_and(|id| self.devices.contains(&id)) =>
            {
                Some(Inherit)
            }
            Expression::StaticMemberExpression(_) => Some(Unknown),
            Expression::LogicalExpression(expr) => {
                let left = if expr.operator == oxc_ast::ast::LogicalOperator::And {
                    // A falsy guard supplies no options.
                    Inherit
                } else {
                    self.branch(&expr.left, scope)
                };
                // A resolved factory returns a truthy object. Its fallback
                // cannot change those settings. An unreadable return stays unknown.
                if expr.operator != oxc_ast::ast::LogicalOperator::And
                    && matches!(left, Base(_) | Replace | Factory(_))
                {
                    return Some(left);
                }
                Some(combine(left, self.branch(&expr.right, scope), true))
            }
            _ => None,
        }
    }

    fn branch(&self, value: &Expression<'_>, scope: &Scoping) -> SuiteOptions {
        self.options(value, scope).unwrap_or_else(|| {
            let status = key_status(&self.key_values, scope);
            literal(value, &status)
        })
    }
}

// Keep unresolved imports until linking. Flatten repeated aliases so a chain
// of spreads cannot double the amount of stored evidence at every step.
fn combine(left: SuiteOptions, right: SuiteOptions, mut conditional: bool) -> SuiteOptions {
    use SuiteOptions::Combined;
    let mut parts = Vec::new();
    for item in [left, right] {
        let values = match item {
            Combined {
                parts,
                conditional: choice,
            } => {
                conditional |= choice;
                parts
            }
            other => vec![other],
        };
        for value in values {
            if !parts.contains(&value) {
                parts.push(value);
            }
        }
    }
    Combined { parts, conditional }
}
