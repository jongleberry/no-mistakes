//! Retain only what can render. Other expressions in the function (callbacks,
//! attribute values, unused JSX) are still visited by the ordinary file walk.

mod returns;

use super::bindings::module_symbol;
use super::interactive::{self, Interactive, InteractiveStatus, UncertainInteractive};
use super::native;
use super::props::{self, Ancestor, ChildrenProp};
use super::Collector;
use oxc_ast::ast::{
    Expression, JSXAttributeValue, JSXChild, JSXElement, JSXElementName, LogicalOperator,
};
use oxc_semantic::SymbolId;

#[derive(Clone)]
pub(crate) enum Render {
    Field(String, String),
    Absent,
    Text,
    Unknown,
    Control(&'static str, Box<Self>),
    Interactive(Interactive, Box<Self>),
    UncertainInteractive(UncertainInteractive, Box<Self>),
    Children,
    Many(Vec<Self>),
    Formatter(String),
    Call(String, Box<Self>, Supply),
}

#[derive(Clone, Copy)]
pub(crate) enum Supply {
    Missing,
    Present,
    Dynamic,
}

fn supply(el: &JSXElement<'_>) -> Supply {
    if props::has_effective_jsx_children(&el.children) {
        if el
            .children
            .iter()
            .any(|c| matches!(c, JSXChild::ExpressionContainer(_) | JSXChild::Spread(_)))
        {
            return Supply::Dynamic;
        }
        return Supply::Present;
    }
    match props::children_prop(&el.opening_element) {
        ChildrenProp::Absent => Supply::Missing,
        ChildrenProp::Attribute(_, attr)
            if !matches!(attr.value, Some(JSXAttributeValue::ExpressionContainer(_))) =>
        {
            Supply::Present
        }
        _ => Supply::Dynamic,
    }
}

use Render::{Absent, Call, Children, Control, Many, Text, Unknown};

impl Collector<'_, '_, '_> {
    pub(super) fn render(&self, expr: &Expression<'_>, item: Option<SymbolId>) -> Render {
        let inner = expr.get_inner_expression();
        if self.primitive(inner, item) {
            return Text;
        }
        if self
            .owner
            .as_ref()
            .is_some_and(|o| o.own.is_children(inner, self.scoping))
        {
            return Children;
        }
        match inner {
            Expression::Identifier(id) => super::bindings::symbol(self.scoping, id)
                .and_then(|sym| self.held.get(&sym))
                .cloned()
                .unwrap_or(Unknown),
            Expression::JSXElement(el) => self.element(el, item),
            Expression::JSXFragment(f) => self.nodes(&f.children, item),
            Expression::ConditionalExpression(c) => Many(vec![
                self.render(&c.consequent, item),
                self.render(&c.alternate, item),
            ]),
            Expression::LogicalExpression(l) if l.operator == LogicalOperator::And => {
                self.render(&l.right, item)
            }
            Expression::LogicalExpression(l) => Many(vec![
                self.render(&l.left, item),
                self.render(&l.right, item),
            ]),
            Expression::CallExpression(call) => self
                .list(call)
                .or_else(|| self.formatter(call))
                .unwrap_or(Unknown),
            _ => self.label(inner).unwrap_or(Unknown),
        }
    }

    fn nodes(&self, nodes: &[JSXChild<'_>], item: Option<SymbolId>) -> Render {
        Many(
            nodes
                .iter()
                .map(|node| match node {
                    JSXChild::Element(el) => self.element(el, item),
                    JSXChild::Fragment(f) => self.nodes(&f.children, item),
                    JSXChild::ExpressionContainer(c) => c
                        .expression
                        .as_expression()
                        .map_or(Text, |e| self.render(e, item)),
                    JSXChild::Text(_) => Text,
                    JSXChild::Spread(_) => Unknown,
                })
                .collect(),
        )
    }

    fn content(&self, el: &JSXElement<'_>, item: Option<SymbolId>) -> Render {
        if props::has_effective_jsx_children(&el.children) {
            return self.nodes(&el.children, item);
        }
        match props::children_prop(&el.opening_element) {
            ChildrenProp::Absent => Absent,
            ChildrenProp::Spread(_) => Unknown,
            ChildrenProp::Attribute(_, attr) => match &attr.value {
                Some(JSXAttributeValue::Element(child)) => self.element(child, item),
                Some(JSXAttributeValue::Fragment(f)) => self.nodes(&f.children, item),
                Some(JSXAttributeValue::ExpressionContainer(c)) => c
                    .expression
                    .as_expression()
                    .map_or(Unknown, |e| self.render(e, item)),
                _ => Text,
            },
        }
    }

    pub(super) fn element(&self, el: &JSXElement<'_>, item: Option<SymbolId>) -> Render {
        let opening = &el.opening_element;
        if let JSXElementName::IdentifierReference(id) = &opening.name {
            if module_symbol(self.scoping, id).is_none() {
                return Unknown;
            }
            return Call(
                id.name.to_string(),
                Box::new(self.content(el, item)),
                supply(el),
            );
        }
        let tag = props::tag_name(opening);
        let status = interactive::classify(tag, opening, self.scoping);
        match props::classify_control(tag, opening) {
            Some(Ancestor::Definite(name)) => Control(name, Box::new(self.content(el, item))),
            Some(_) => {
                let inner = self.content(el, item);
                let inner = match status {
                    Some(InteractiveStatus::Definite(kind)) => {
                        Render::Interactive(kind, Box::new(inner))
                    }
                    _ => inner,
                };
                Many(vec![Unknown, inner])
            }
            None if props::has_inner_html(opening) => match status {
                Some(InteractiveStatus::Definite(kind)) => {
                    Many(vec![Render::Interactive(kind, Box::new(Absent)), Unknown])
                }
                _ => Unknown,
            },
            None if native::html(tag) || native::svg(tag) => {
                let inner = self.content(el, item);
                match status {
                    Some(InteractiveStatus::Definite(kind)) => {
                        Render::Interactive(kind, Box::new(inner))
                    }
                    Some(InteractiveStatus::Uncertain(u)) => {
                        Render::UncertainInteractive(u, Box::new(inner))
                    }
                    None => inner,
                }
            }
            None => Unknown,
        }
    }
}
