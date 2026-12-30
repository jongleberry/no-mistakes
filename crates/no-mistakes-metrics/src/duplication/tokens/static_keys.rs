use oxc_ast::ast::{JSXAttributeName, JSXElementName, PropertyKey};
use oxc_ast_visit::{walk, Visit};
use std::collections::BTreeSet;

#[derive(Default)]
pub(super) struct StaticKeys(pub(super) BTreeSet<u32>);

impl<'a> Visit<'a> for StaticKeys {
    fn visit_jsx_element_name(&mut self, name: &JSXElementName<'a>) {
        match name {
            JSXElementName::Identifier(identifier) => {
                self.0.insert(identifier.span.start);
            }
            JSXElementName::NamespacedName(name) => {
                self.0.insert(name.namespace.span.start);
                self.0.insert(name.name.span.start);
            }
            _ => {}
        }
    }

    fn visit_jsx_attribute_name(&mut self, name: &JSXAttributeName<'a>) {
        match name {
            JSXAttributeName::Identifier(identifier) => {
                self.0.insert(identifier.span.start);
            }
            JSXAttributeName::NamespacedName(name) => {
                self.0.insert(name.namespace.span.start);
                self.0.insert(name.name.span.start);
            }
        }
    }

    fn visit_property_key(&mut self, key: &PropertyKey<'a>) {
        if let PropertyKey::StaticIdentifier(identifier) = key {
            self.0.insert(identifier.span.start);
        }
        walk::walk_property_key(self, key);
    }
}
