//! Import attributes are part of a module specifier.

use super::Collector;
use no_mistakes_ts_facts::ast::property_key_name;
use oxc_ast::ast::{Expression, ObjectPropertyKind, PropertyKey};
use oxc_ast_visit::Visit;

impl<'a> Collector {
    /// `import(source, { with: { ... } })`: the attributes are part of the specifier.
    pub(super) fn visit_import_options(&mut self, options: &Expression<'a>) {
        let Expression::ObjectExpression(object) = options.get_inner_expression() else {
            self.visit_expression(options);
            return;
        };
        for property in &object.properties {
            let is_attributes = matches!(
                property,
                ObjectPropertyKind::ObjectProperty(property)
                    if is_attributes_key(&property.key)
                        && matches!(
                            property.value.get_inner_expression(),
                            Expression::ObjectExpression(_)
                        )
            );
            if !is_attributes {
                self.visit_object_property_kind(property);
            }
        }
    }
}

fn is_attributes_key(key: &PropertyKey<'_>) -> bool {
    property_key_name(key).is_some_and(|name| name == "with" || name == "assert")
}
