mod escape;

use super::{unwrap_ts_wrappers, Expression, ScopeVisitor};
use oxc_ast::ast::{CallExpression, IdentifierReference};

pub(in crate::embedded::walk::transaction) fn end_alias(
    visitor: &mut ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
    call: &CallExpression<'_>,
) -> Option<Option<std::num::NonZeroU32>> {
    let identity = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)?;
    let captured = visitor.transaction_options.aliases.get(&identity)?;
    if captured.callable && !matches!(unwrap_ts_wrappers(&call.callee), Expression::Identifier(_)) {
        return None;
    }
    let identity = visitor.scopes.iter_mut().rev().find_map(|scope| {
        let binding = scope.get_mut(&captured.name)?;
        (binding.value_identity == Some(captured.identity))
            .then(|| binding.value_identity.take())
            .flatten()
    });
    super::super::super::super::transaction_flow::complete_boundary(visitor, call, identity);
    Some(identity)
}

pub(super) fn note_inventory_object(
    visitor: &mut ScopeVisitor<'_>,
    identity: std::num::NonZeroU32,
    object: &oxc_ast::ast::ObjectExpression<'_>,
) {
    use oxc_ast::ast::ObjectPropertyKind;
    let mut entries: Vec<(super::Captured, String)> = Vec::new();
    for prop in &object.properties {
        match prop {
            ObjectPropertyKind::SpreadProperty(spread) => {
                let arg = crate::embedded::walk::inventory_helpers::unwrap_empty_object_fallback(
                    &spread.argument,
                );
                let is_inventory_object = matches!(
                    arg,
                    Expression::Identifier(id)
                        if visitor
                            .lookup(id.name.as_str())
                            .and_then(|binding| binding.value_identity)
                            .is_some_and(|inner_id| {
                                visitor
                                    .transaction_options
                                    .inventory_objects
                                    .contains_key(&inner_id)
                            })
                );
                if is_inventory_object {
                    if !entries.is_empty() {
                        return;
                    }
                    if let Expression::Identifier(id) = arg {
                        if let Some(inner_id) = visitor
                            .lookup(id.name.as_str())
                            .and_then(|binding| binding.value_identity)
                        {
                            if let Some(inner_entries) =
                                visitor.transaction_options.inventory_objects.get(&inner_id)
                            {
                                entries.extend(
                                    inner_entries
                                        .iter()
                                        .filter(|(captured, _)| captured.in_scope(visitor))
                                        .cloned(),
                                );
                            }
                        }
                    }
                    continue;
                }
                entries.clear();
            }
            ObjectPropertyKind::ObjectProperty(prop) => {
                let Some(key) = prop
                    .key
                    .static_name()
                    .filter(|_| !prop.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned))
                else {
                    entries.clear();
                    continue;
                };
                entries.retain(|(_, existing)| existing != &key);
                if let Some(captured) = inventory_value_receiver(visitor, &prop.value)
                    .and_then(|value| super::captured(visitor, value))
                {
                    entries.push((captured.0, key));
                }
            }
            ObjectPropertyKind::MethodProperty(method) => {
                let Some(key) = method
                    .key
                    .static_name()
                    .filter(|_| !method.key.is_computed())
                    .and_then(|name| name.as_str().map(str::to_owned))
                else {
                    entries.clear();
                    continue;
                };
                entries.retain(|(_, existing)| existing != &key);
            }
        }
    }
    if !entries.is_empty() {
        visitor
            .transaction_options
            .inventory_objects
            .insert(identity, entries);
    }
}

fn inventory_value_receiver<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    let value = unwrap_ts_wrappers(expression);
    match value {
        Expression::Identifier(_) => Some(value),
        Expression::StaticMemberExpression(member)
            if !member.optional && matches!(member.property.name.as_str(), "query" | "client") =>
        {
            (!callable(visitor, &member.object)).then(|| unwrap_ts_wrappers(&member.object))
        }
        _ => None,
    }
}

pub(super) fn mutate(visitor: &mut ScopeVisitor<'_>, expression: &Expression<'_>) {
    escape::mutate(visitor, expression);
}

fn captured_alias<'v>(
    visitor: &'v ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> Option<&'v super::Captured> {
    if visitor.transaction_options.aliases.is_empty() {
        return None;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    let identity = visitor.lookup(id.name.as_str())?.value_identity?;
    visitor.transaction_options.aliases.get(&identity)
}

/// A `const` alias of `tx.query`.
pub(in crate::embedded::walk) fn callable(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> bool {
    captured_alias(visitor, expression).is_some_and(|captured| captured.callable)
}

/// A `const` alias of the transaction itself, not of its `.query`.
pub(in crate::embedded::walk) fn transaction_alias(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> bool {
    captured_alias(visitor, expression).is_some_and(|captured| !captured.callable)
}
