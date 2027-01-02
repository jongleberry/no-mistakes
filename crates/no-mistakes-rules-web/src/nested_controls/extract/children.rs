//! Walk effective JSX content with its enclosing control.

use super::{Ancestor, Collector, Item, UnanalyzableReason};
use oxc_ast::ast::{JSXAttribute, JSXAttributeValue, JSXChild, JSXExpression};
use oxc_ast_visit::Visit;

impl<'a> Collector<'_, '_, 'a> {
    pub(super) fn children_attribute(
        &mut self,
        attr: &JSXAttribute<'a>,
        ancestor: Option<Ancestor>,
    ) {
        match &attr.value {
            None | Some(JSXAttributeValue::StringLiteral(_)) => {}
            Some(JSXAttributeValue::Element(el)) => {
                self.ancestor = ancestor;
                self.visit_jsx_element(el);
            }
            Some(JSXAttributeValue::Fragment(frag)) => {
                self.ancestor = ancestor;
                self.visit_jsx_fragment(frag);
            }
            Some(JSXAttributeValue::ExpressionContainer(c)) => {
                self.child_expression(&c.expression, c.span.start, ancestor);
            }
        }
    }

    fn child_expression(
        &mut self,
        expression: &JSXExpression<'a>,
        span_start: u32,
        ancestor: Option<Ancestor>,
    ) {
        if let Some(expression) = expression.as_expression() {
            self.value(expression, span_start, ancestor);
        }
    }

    pub(super) fn children(&mut self, children: &[JSXChild<'a>], ancestor: Option<Ancestor>) {
        for child in children {
            match child {
                JSXChild::Element(el) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_element(el);
                }
                JSXChild::Fragment(frag) => {
                    self.ancestor = ancestor;
                    self.visit_jsx_fragment(frag);
                }
                JSXChild::Text(_) => {}
                JSXChild::ExpressionContainer(c) => {
                    self.child_expression(&c.expression, c.span.start, ancestor);
                }
                JSXChild::Spread(spread) => {
                    if let Some(outer) = ancestor {
                        let item = Item::Unanalyzable(UnanalyzableReason::ChildSpread(
                            no_mistakes_rule_kernel::text::source_excerpt(
                                spread.span.source_text(self.source),
                            ),
                        ));
                        self.record(spread.span.start, item, outer);
                    }
                    self.ancestor = None;
                    self.visit_jsx_spread_child(spread);
                }
            }
        }
    }
}
