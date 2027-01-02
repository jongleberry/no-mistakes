use super::Ctx;
use oxc_ast::ast::{
    JSXAttributeItem, JSXAttributeValue, JSXChild, JSXElement, JSXElementName, JSXExpression,
};

impl Ctx<'_, '_, '_> {
    pub(super) fn jsx_element(&mut self, el: &JSXElement<'_>) -> bool {
        let name_ok = match &el.opening_element.name {
            JSXElementName::Identifier(id) => id
                .name
                .chars()
                .next()
                .is_some_and(|c| c.is_ascii_lowercase()),
            JSXElementName::IdentifierReference(id) => self.identifier(id),
            JSXElementName::NamespacedName(_)
            | JSXElementName::MemberExpression(_)
            | JSXElementName::ThisExpression(_) => false,
        };
        name_ok
            && el.opening_element.attributes.iter().all(|attr| match attr {
                JSXAttributeItem::Attribute(a) => match &a.value {
                    None | Some(JSXAttributeValue::StringLiteral(_)) => true,
                    Some(JSXAttributeValue::ExpressionContainer(c)) => {
                        c.expression.as_expression().is_none_or(|e| self.expr(e))
                    }
                    Some(JSXAttributeValue::Element(e)) => self.jsx_element(e),
                    Some(JSXAttributeValue::Fragment(f)) => {
                        f.children.iter().all(|c| self.jsx_child(c))
                    }
                },
                JSXAttributeItem::SpreadAttribute(s) => self.expr(&s.argument),
            })
            && el.children.iter().all(|c| self.jsx_child(c))
    }

    pub(super) fn jsx_child(&mut self, child: &JSXChild<'_>) -> bool {
        match child {
            JSXChild::Text(_) => true,
            JSXChild::Element(e) => self.jsx_element(e),
            JSXChild::Fragment(f) => f.children.iter().all(|c| self.jsx_child(c)),
            JSXChild::ExpressionContainer(c) => match &c.expression {
                JSXExpression::EmptyExpression(_) => true,
                other => other.as_expression().is_some_and(|e| self.expr(e)),
            },
            JSXChild::Spread(s) => self.expr(&s.expression),
        }
    }
}
