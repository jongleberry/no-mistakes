//! Retain only what can render. Other expressions in the function (callbacks,
//! attribute values, unused JSX) are still visited by the ordinary file walk.

use super::bindings::{module_symbol, Body};
use super::native::{self, Status};
use super::props::{self, ChildrenProp};
use super::Collector;
use oxc_ast::ast::{
    Expression, FunctionBody, JSXAttributeValue, JSXChild, JSXElement, JSXElementName,
    LogicalOperator, Statement,
};
use oxc_semantic::SymbolId;

#[derive(Clone)]
pub(crate) enum Render {
    Absent,
    Text,
    Unknown,
    Control(&'static str, Box<Self>),
    Children,
    Many(Vec<Self>),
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
    pub(super) fn output(&self, body: Body<'_, '_>) -> Render {
        match body {
            Body::Expression(expr) => self.render(expr, None),
            Body::Block(block) => self.returns(block, None),
            Body::Missing => Unknown,
        }
    }

    pub(super) fn returns(&self, block: &FunctionBody<'_>, item: Option<SymbolId>) -> Render {
        let mut values = Vec::new();
        for stmt in &block.statements {
            let ret = match stmt {
                Statement::VariableDeclaration(_) => continue,
                Statement::ReturnStatement(ret) => ret,
                Statement::IfStatement(branch) if branch.alternate.is_none() => {
                    let Statement::ReturnStatement(ret) = &branch.consequent else {
                        return Unknown;
                    };
                    ret
                }
                _ => return Unknown,
            };
            if let Some(value) = &ret.argument {
                values.push(self.render(value, item));
            }
            if matches!(stmt, Statement::ReturnStatement(_)) {
                break;
            }
        }
        if values.len() == 1 {
            values.remove(0)
        } else {
            Many(values)
        }
    }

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
            Expression::CallExpression(call) => self.list(call).unwrap_or(Unknown),
            _ => Unknown,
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
        let Some(tag) = native::html(tag).or_else(|| native::svg(tag)) else {
            return Unknown;
        };
        match native::status(opening, tag) {
            Status::Active(tag) => Control(tag, Box::new(self.content(el, item))),
            Status::Plain => self.content(el, item),
            Status::Unknown => Many(vec![Unknown, self.content(el, item)]),
        }
    }
}
