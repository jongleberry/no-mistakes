use super::super::MAX_DEPTH;
use super::{Resolved, Scope};
use oxc_ast::ast::{Expression, ObjectExpression, ObjectPropertyKind};

enum PropLookup<'a, 'b, 'c> {
    Missing,
    Found(&'a Expression<'a>, Scope<'a, 'b, 'c>),
    Opaque,
}

impl<'a, 'b, 'c> Scope<'a, 'b, 'c> {
    pub(in super::super) fn property(
        &self,
        object: &'a ObjectExpression<'a>,
        key: &str,
    ) -> Option<(&'a Expression<'a>, Scope<'a, 'b, 'c>)> {
        match lookup_property(object, key, self, 0) {
            PropLookup::Found(value, scope) => Some((value, scope)),
            PropLookup::Missing | PropLookup::Opaque => None,
        }
    }
}

fn lookup_property<'a, 'b, 'c>(
    object: &'a ObjectExpression<'a>,
    key: &str,
    scope: &Scope<'a, 'b, 'c>,
    depth: usize,
) -> PropLookup<'a, 'b, 'c> {
    if depth >= MAX_DEPTH {
        return PropLookup::Opaque;
    }
    let mut found = PropLookup::Missing;
    for prop in &object.properties {
        match prop {
            ObjectPropertyKind::ObjectProperty(prop) => {
                let name = no_mistakes_ts_facts::ast::property_key_name(&prop.key);
                if prop.key.is_computed() && name.is_none() {
                    found = PropLookup::Opaque;
                } else if name.as_deref() == Some(key) {
                    found = PropLookup::Found(&prop.value, scope.clone());
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                let name = no_mistakes_ts_facts::ast::property_key_name(&method.key);
                if (method.key.is_computed() && name.is_none()) || name.as_deref() == Some(key) {
                    found = PropLookup::Opaque;
                }
            }
            ObjectPropertyKind::SpreadProperty(spread) => {
                match scope.resolve_expr_in_scope(&spread.argument) {
                    Resolved::Expr(Expression::ObjectExpression(nested), nested_scope) => {
                        match lookup_property(nested, key, &nested_scope, depth + 1) {
                            PropLookup::Missing => {}
                            next => found = next,
                        }
                    }
                    _ => found = PropLookup::Opaque,
                }
            }
        }
    }
    found
}
