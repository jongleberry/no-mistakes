//! What a value rendered into a control, or passed to a component, can contain.

use super::facts::Item;
use super::props::{Ancestor, Kind, ReportMode, UnanalyzableReason};
use super::{Collector, Render};
use oxc_ast::ast::{Expression, LogicalOperator};
use oxc_ast_visit::Visit;

impl<'a> Collector<'_, '_, 'a> {
    /// File a finding where `outer` says the content ends up.
    pub(super) fn record(&mut self, offset: u32, item: Item, outer: Ancestor) {
        let offset = offset as usize;
        let (kind, mode) = match (item, outer) {
            (item, Ancestor::Deferred(index)) => {
                self.facts.uses[index].items.push((offset, item));
                return;
            }
            (item @ Item::Rendered(..), outer) => {
                self.facts.rendered.push((offset, item, outer));
                return;
            }
            (Item::Control(inner), Ancestor::Definite(outer)) => {
                (Kind::Nested { inner, outer }, ReportMode::Always)
            }
            (Item::Control(_), Ancestor::UncertainLink) => (
                Kind::Unanalyzable(UnanalyzableReason::UncertainHref),
                ReportMode::Always,
            ),
            (Item::Interactive(inner), Ancestor::Definite(outer)) => (
                Kind::NestedInteractive { inner, outer },
                ReportMode::InteractiveOnly,
            ),
            (Item::Interactive(_), Ancestor::UncertainLink) => (
                Kind::Unanalyzable(UnanalyzableReason::UncertainHref),
                ReportMode::InteractiveOnly,
            ),
            (Item::UncertainInteractive(u), _) => (
                Kind::Unanalyzable(UnanalyzableReason::UncertainInteractive(u)),
                ReportMode::InteractiveOnly,
            ),
            (Item::UnanalyzableUnlessInteractive(reason), _) => {
                (Kind::Unanalyzable(reason), ReportMode::NonInteractiveOnly)
            }
            (Item::Unanalyzable(reason), _) => (Kind::Unanalyzable(reason), ReportMode::Always),
        };
        self.matches.push((offset as u32, kind, mode));
    }

    /// Mark own `children` placed through a spread inside an unsupported wrapper.
    pub(super) fn mark_wrapped_children(&mut self, offset: u32) {
        if let Some(owner) = self.owner.as_ref() {
            let component = self.facts.components.entry(owner.name.clone()).or_default();
            component.uncertain = true;
            component.unfollowed.push(offset as usize);
        }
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
            Some(Ancestor::Definite(tag)) => {
                component.control.get_or_insert(tag);
                component.unfollowed.push(offset as usize);
            }
            Some(Ancestor::UncertainLink) => {
                component.uncertain = true;
                component.unfollowed.push(offset as usize);
            }
            _ if self.wrapped_in_control => {
                component.uncertain = true;
                component.unfollowed.push(offset as usize);
            }
            None => component.outside = true,
            Some(Ancestor::Deferred(_)) => component.forwards.extend(target),
        }
    }

    /// Whether `expression` is the `children` of the component being read.
    fn is_own_children(&self, expression: &Expression<'_>) -> bool {
        self.owner
            .as_ref()
            .is_some_and(|owner| owner.own.is_children(expression, self.scoping))
    }

    /// Follow one rendered value, opening the choices it makes.
    pub(super) fn value(
        &mut self,
        expression: &Expression<'a>,
        offset: u32,
        ancestor: Option<Ancestor>,
    ) {
        self.branch(expression, offset, ancestor, false);
    }

    // All alternatives at this offset belong to one JSX expression. Use
    // the same reason so two unknown branches produce a single advisory.
    fn branch(
        &mut self,
        expression: &Expression<'a>,
        offset: u32,
        ancestor: Option<Ancestor>,
        choice: bool,
    ) {
        let inner = expression.get_inner_expression();
        if !self.checking_default && self.is_own_children(inner) {
            self.place_own_children(offset, ancestor);
            let default = self
                .owner
                .as_ref()
                .and_then(|owner| owner.own.default_children);
            if let Some((default_expr, default_offset)) = default.filter(|_| ancestor.is_some()) {
                self.checking_default = true;
                self.value(default_expr, default_offset, ancestor);
                self.checking_default = false;
            }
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
                self.condition(&choice.test);
                self.branch(&choice.consequent, offset, ancestor, true);
                self.branch(&choice.alternate, offset, ancestor, true);
            }
            // A falsy left side renders nothing or text, never a control.
            Expression::LogicalExpression(logical) if logical.operator == LogicalOperator::And => {
                self.condition(&logical.left);
                self.branch(&logical.right, offset, ancestor, choice);
            }
            // `a || b` and `a ?? b` render either side.
            Expression::LogicalExpression(logical) => {
                self.branch(&logical.left, offset, ancestor, true);
                self.branch(&logical.right, offset, ancestor, true);
            }
            _ if self.primitive(inner, None) => self.read_only(inner),
            _ => {
                if let Some(outer) = ancestor {
                    let reason = if choice {
                        UnanalyzableReason::ChildChoice
                    } else {
                        self.child_reason(inner)
                    };
                    let item = match self.render(inner, None) {
                        Render::Unknown => Item::Unanalyzable(reason),
                        tree => Item::Rendered(tree, reason),
                    };
                    self.record(offset, item, outer);
                }
                self.read_only(expression);
            }
        }
    }

    fn child_reason(&self, expr: &Expression<'_>) -> UnanalyzableReason {
        use oxc_ast::ast::ChainElement;
        use UnanalyzableReason::{ChildCall, ChildExpression, ChildField, UntracedChildren};
        match expr {
            Expression::Identifier(id)
                if super::bindings::symbol(self.scoping, id)
                    .is_some_and(|sym| self.child_inputs.contains(&sym)) =>
            {
                UntracedChildren
            }
            Expression::CallExpression(_) => ChildCall,
            Expression::StaticMemberExpression(_) | Expression::ComputedMemberExpression(_) => {
                ChildField
            }
            Expression::ChainExpression(chain) => match chain.expression {
                ChainElement::CallExpression(_) => ChildCall,
                _ => ChildField,
            },
            _ => ChildExpression,
        }
    }

    /// Walk an expression whose rendered content is not followed.
    fn read_only(&mut self, expression: &Expression<'a>) {
        let prev_wrapped = self.wrapped_in_control;
        self.ancestor = None;
        self.wrapped_in_control = false;
        self.visit_expression(expression);
        self.wrapped_in_control = prev_wrapped;
    }
}
