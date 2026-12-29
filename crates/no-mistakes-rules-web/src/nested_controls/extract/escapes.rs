//! Reads that may render a value where the rule does not look.

use super::bindings::{module_symbol, reads_value, symbol};
use super::facts::Target;
use super::Collector;
use oxc_ast::ast::{Expression, IdentifierReference, LogicalOperator, UnaryOperator};
use oxc_ast_visit::Visit;

/// JSX renders a capitalized name, a default export or a namespace member.
fn may_be_component(name: &str) -> bool {
    name == "default" || name == "*" || name.starts_with(|c: char| c.is_uppercase())
}

impl<'a> Collector<'_, '_, 'a> {
    /// The component's own `children` may be rendered outside any control.
    fn escape(&mut self) {
        if let Some(owner) = &self.owner {
            let component = self.facts.components.entry(owner.name.clone()).or_default();
            component.outside = true;
        }
    }

    /// A name used as a value: its own `children`, or a component handed on.
    pub(super) fn value_reference(&mut self, reference: &IdentifierReference<'_>) {
        if !reads_value(self.scoping, reference) {
            return;
        }
        let found = symbol(self.scoping, reference);
        let own = self.owner.as_ref().is_some_and(|owner| {
            found.is_some_and(|found| {
                owner.own.children == Some(found) || owner.own.carriers.contains(&found)
            })
        });
        if own {
            self.escape();
            return;
        }
        if self.followed.contains(&reference.span.start)
            || module_symbol(self.scoping, reference).is_none()
        {
            return;
        }
        let name = reference.name.as_str();
        match self.facts.imports.get(name) {
            Some((source, imported)) => {
                if may_be_component(imported) {
                    let target = Target::Import(source.clone(), imported.clone());
                    self.facts.values.insert(target);
                }
            }
            None if may_be_component(name) => {
                self.facts.values.insert(Target::Local(name.to_owned()));
            }
            None => {}
        }
    }

    /// Resolve a local import binding through local aliases with a cycle guard.
    pub(super) fn resolve_import<'b>(&'b self, mut local: &'b str) -> Option<(String, String)> {
        let mut seen = no_mistakes_core::fx::FxHashSet::default();
        loop {
            if let Some(binding) = self.facts.imports.get(local) {
                return Some(binding.clone());
            }
            let alias = self.facts.aliases.get(local)?;
            if !seen.insert(local) {
                return None;
            }
            local = alias.as_str();
        }
    }

    /// Handle `object.property`; false leaves it to the ordinary walk.
    pub(super) fn member_read(&mut self, object: &Expression<'_>, property: &str) -> bool {
        let Expression::Identifier(object) = object else {
            return false;
        };
        let found = symbol(self.scoping, object);
        let carrier = self
            .owner
            .as_ref()
            .is_some_and(|owner| found.is_some_and(|found| owner.own.carriers.contains(&found)));
        if carrier {
            if property == "children" {
                self.escape();
            }
            return true;
        }
        if module_symbol(self.scoping, object).is_none() {
            return false;
        }
        // `Button.displayName` renders nothing; `UI.Button` hands a component on.
        if let Some((source, imported)) = self.resolve_import(object.name.as_str()) {
            if may_be_component(property) && may_be_component(&imported) {
                self.facts.values.insert(match imported.as_str() {
                    "*" => Target::Import(source, property.to_owned()),
                    _ => Target::Member(source, imported, property.to_owned()),
                });
            }
        }
        true
    }

    /// An expression that only decides what renders.
    pub(super) fn condition(&mut self, expression: &Expression<'a>) {
        let inner = expression.get_inner_expression();
        let own = self.owner.as_ref().is_some_and(|owner| {
            owner.own.is_children(inner, self.scoping)
                || owner.own.carries_children(inner, self.scoping)
        });
        if own {
            return;
        }
        match inner {
            Expression::LogicalExpression(logical) => {
                self.condition(&logical.left);
                self.condition(&logical.right);
            }
            Expression::UnaryExpression(unary)
                if matches!(
                    unary.operator,
                    UnaryOperator::LogicalNot | UnaryOperator::Typeof
                ) =>
            {
                self.condition(&unary.argument);
            }
            Expression::BinaryExpression(binary) => {
                self.condition(&binary.left);
                self.condition(&binary.right);
            }
            _ => {
                self.ancestor = None;
                self.visit_expression(expression);
            }
        }
    }

    /// `a && b` renders `b`, or the falsy `a`, which holds no control.
    pub(super) fn logical(&mut self, operator: LogicalOperator, left: &Expression<'a>) {
        if operator == LogicalOperator::And {
            self.condition(left);
        } else {
            self.ancestor = None;
            self.visit_expression(left);
        }
    }
}
