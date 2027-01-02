use super::{Link, Links};
use oxc_ast::ast::{Expression, ObjectPattern};
use oxc_semantic::Scoping;

impl Links {
    pub fn record_object_pattern(
        &mut self,
        pattern: &ObjectPattern<'_>,
        expr: &Expression<'_>,
        scope: &Scoping,
    ) {
        let object = self.shape(expr, scope);
        if let Some(rest) = &pattern.rest {
            for id in rest.argument.get_binding_identifiers() {
                if let Some(dest) = id.symbol_id.get() {
                    self.connect(dest, expr, Link::Copy, scope);
                    self.shapes.insert(dest, object.clone());
                }
            }
        }
        for prop in &pattern.properties {
            let name = (!prop.key.is_computed())
                .then(|| prop.key.static_name())
                .flatten();
            let field = name
                .as_ref()
                .and_then(|k| k.as_str())
                .map(|k| object.field(k))
                .unwrap_or_default();
            for id in prop.value.get_binding_identifiers() {
                let Some(dest) = id.symbol_id.get() else {
                    continue;
                };
                let shape = field.binding(&prop.value, dest);
                if !shape.scalar() {
                    self.connect(dest, expr, Link::Row, scope);
                }
                self.shapes.insert(dest, shape);
            }
        }
    }
}
