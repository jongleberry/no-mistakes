//! What a value rendered into a control, or passed to a component, can contain.

use super::facts::Item;
use super::props::{self, Ancestor, Kind, UnanalyzableReason};
use super::Collector;
use oxc_ast::ast::{Expression, LogicalOperator};
use oxc_ast_visit::Visit;

impl Collector {
    /// File a finding where `outer` says the content ends up.
    pub(super) fn record(&mut self, offset: u32, item: Item, outer: Ancestor) {
        let offset = offset as usize;
        let kind = match (item, outer) {
            (item, Ancestor::Deferred(index)) => {
                self.facts.uses[index].items.push((offset, item));
                return;
            }
            (Item::Control(inner), Ancestor::Definite(outer)) => Kind::Nested { inner, outer },
            (Item::Control(_), Ancestor::UncertainLink) => {
                Kind::Unanalyzable(UnanalyzableReason::UncertainHref)
            }
            (Item::Unanalyzable(reason), _) => Kind::Unanalyzable(reason),
        };
        self.matches.push((offset as u32, kind));
    }

    /// The component's own `children` are placed under `ancestor`.
    fn place_own_children(&mut self, offset: u32, ancestor: Option<Ancestor>) {
        let Some(owner) = self.owner.as_ref() else {
            return;
        };
        let target = match ancestor {
            Some(Ancestor::Deferred(index)) => Some(self.facts.uses[index].target.clone()),
            _ => None,
        };
        let component = self.facts.components.entry(owner.name.clone()).or_default();
        match ancestor {
            None => component.outside = true,
            Some(Ancestor::Definite(tag)) => {
                component.control.get_or_insert(tag);
                component.unfollowed.push(offset as usize);
            }
            Some(Ancestor::UncertainLink) => {
                component.uncertain = true;
                component.unfollowed.push(offset as usize);
            }
            Some(Ancestor::Deferred(_)) => component.forwards.extend(target),
        }
    }

    /// Whether `expression` is the `children` of the component being read.
    fn is_own_children(&self, expression: &Expression<'_>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|owner| owner.own.is_children(expression))
    }

    /// Follow one rendered value, opening the choices it makes.
    pub(super) fn value(
        &mut self,
        expression: &Expression<'_>,
        offset: u32,
        ancestor: Option<Ancestor>,
    ) {
        let inner = expression.get_inner_expression();
        if self.is_own_children(inner) {
            self.place_own_children(offset, ancestor);
            return;
        }
        match inner {
            Expression::JSXElement(element) => {
                self.ancestor = ancestor;
                self.visit_jsx_element(element);
            }
            Expression::JSXFragment(fragment) => {
                self.ancestor = ancestor;
                self.visit_jsx_fragment(fragment);
            }
            Expression::ConditionalExpression(choice) => {
                self.read_only(&choice.test);
                self.value(&choice.consequent, offset, ancestor);
                self.value(&choice.alternate, offset, ancestor);
            }
            // A falsy left side renders nothing or text, never a control.
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                self.read_only(&logical.left);
                self.value(&logical.right, offset, ancestor);
            }
            Expression::LogicalExpression(logical)
                if logical.operator == LogicalOperator::Coalesce =>
            {
                self.value(&logical.left, offset, ancestor);
                self.value(&logical.right, offset, ancestor);
            }
            _ if props::is_safe_literal_child(inner) => self.read_only(inner),
            _ => {
                if let Some(outer) = ancestor {
                    let reason = UnanalyzableReason::ChildExpression;
                    self.record(offset, Item::Unanalyzable(reason), outer);
                }
                self.read_only(expression);
            }
        }
    }

    /// Visit an expression whose value is not rendered here.
    fn read_only(&mut self, expression: &Expression<'_>) {
        self.ancestor = None;
        self.visit_expression(expression);
    }
}
