use super::super::ScopeVisitor;
use crate::embedded::EmbeddedSqlCall;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference, ObjectPropertyKind};
mod candidates;
mod spread;
mod state;
pub(super) use state::end_alias;
pub(in crate::embedded::walk) use state::{callable, transaction_alias, State};

pub(super) fn annotate(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    fact: &mut EmbeddedSqlCall,
) -> Option<bool> {
    let properties = &visitor.executor_options.executor_option_properties;
    if properties.is_empty() {
        return None;
    }
    let mut found = None;
    let mut receiver_span = None;
    for argument in call.arguments.iter().skip(1) {
        let Some(expression) = argument.as_expression() else {
            return Some(false);
        };
        if let Expression::Identifier(id) = unwrap_ts_wrappers(expression) {
            if found.is_some() {
                return Some(false);
            }
            let Some(captured) = option(visitor, id) else {
                if call.arguments.len() == 2
                    && visitor.lookup(id.name.as_str()).is_some_and(|binding| {
                        !binding.initialized && binding.value_identity.is_some()
                    })
                {
                    return None;
                }
                return Some(false);
            };
            found = Some(captured);
        } else if let Some(copied) = spread::copied(visitor, expression) {
            if found.is_some() {
                return Some(false);
            }
            let mut selected = EmbeddedSqlCall::default();
            copied.apply(&mut selected);
            found = Some(selected);
        } else {
            match receiver(visitor, expression, properties) {
                Some(Some(receiver)) => {
                    if found.is_some() {
                        return Some(false);
                    }
                    let mut selected = EmbeddedSqlCall::default();
                    super::annotate_receiver(visitor, receiver, call.span.start, &mut selected);
                    super::annotate_pending_receiver(visitor, receiver, &mut selected);
                    if let Expression::Identifier(id) = unwrap_ts_wrappers(receiver) {
                        receiver_span = Some(id.span.start);
                    }
                    found = Some(selected);
                }
                Some(None) => return Some(false),
                None => {}
            }
        }
    }
    if let Some(selected) = found {
        if let Some(span) = receiver_span {
            visitor
                .transaction_options
                .option_receiver_reads
                .borrow_mut()
                .insert(span);
        }
        copy_transaction(&selected, fact);
        Some(true)
    } else {
        None
    }
}

fn copy_transaction(source: &EmbeddedSqlCall, target: &mut EmbeddedSqlCall) {
    target.transaction_id = source.transaction_id;
    target.transaction_line = source.transaction_line;
    target.executor_transaction_known = source.executor_transaction_known;
}

pub(super) fn annotate_alias(
    visitor: &ScopeVisitor<'_>,
    receiver: &Expression<'_>,
    fact: &mut EmbeddedSqlCall,
) -> bool {
    state::alias(visitor, receiver, fact)
}

fn option(visitor: &ScopeVisitor<'_>, id: &IdentifierReference<'_>) -> Option<EmbeddedSqlCall> {
    let mut fact = EmbeddedSqlCall::default();
    captured_option(visitor, id)?.apply(&mut fact);
    Some(fact)
}

fn captured_option(
    visitor: &ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
) -> Option<state::Captured> {
    if !visitor.executor_options.track_transaction_helpers {
        return None;
    }
    let identity = visitor.lookup(id.name.as_str())?.value_identity?;
    let captured = visitor.transaction_options.objects.get(&identity)?;
    visitor
        .transaction_options
        .reads
        .borrow_mut()
        .insert(id.span.start);
    captured.valid(visitor).then(|| captured.clone())
}

pub(in crate::embedded::walk) fn option_vars(
    visitor: &ScopeVisitor<'_>,
    id: &IdentifierReference<'_>,
) -> Vec<(EmbeddedSqlCall, String)> {
    if !visitor.executor_options.track_transaction_helpers
        || !visitor.executor_options.preserve_sql_receiver_identity
    {
        return Vec::new();
    }
    let Some(identity) = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
    else {
        return Vec::new();
    };
    let Some(entries) = visitor.transaction_options.inventory_objects.get(&identity) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter(|(captured, _)| captured.in_scope(visitor))
        .map(|(captured, property)| {
            let mut fact = EmbeddedSqlCall::default();
            captured.apply(&mut fact);
            (fact, property.clone())
        })
        .collect()
}

pub(in crate::embedded::walk) fn receiver<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
    properties: &[String],
) -> Option<Option<&'a Expression<'a>>> {
    receiver_with_property(visitor, expression, properties)
        .map(|entry| entry.map(|(_, value)| value))
}

pub(super) fn receiver_with_property<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
    properties: &[String],
) -> Option<Option<(String, &'a Expression<'a>)>> {
    let Expression::ObjectExpression(object) = unwrap_ts_wrappers(expression) else {
        return (!matches!(
            unwrap_ts_wrappers(expression),
            Expression::ArrayExpression(_)
        ))
        .then_some(None);
    };
    let mut selected = None;
    for property in &object.properties {
        let ObjectPropertyKind::ObjectProperty(property) = property else {
            return Some(None);
        };
        let Some(name) = property
            .key
            .static_name()
            .filter(|_| !property.key.is_computed())
            .and_then(|name| name.as_str().map(str::to_owned))
        else {
            return Some(None);
        };
        if !properties.iter().any(|candidate| candidate == &name) {
            continue;
        }
        if selected.is_some() {
            return Some(None);
        }
        selected = Some(match value_receiver(visitor, &property.value) {
            Some(value) => Some((name, value)),
            None => return Some(None),
        });
    }
    selected
}

fn value_receiver<'a>(
    visitor: &ScopeVisitor<'_>,
    expression: &'a Expression<'a>,
) -> Option<&'a Expression<'a>> {
    let value = unwrap_ts_wrappers(expression);
    match value {
        Expression::Identifier(_) => Some(value),
        Expression::StaticMemberExpression(member) if member.property.name == "query" => {
            (!state::callable(visitor, &member.object)).then(|| unwrap_ts_wrappers(&member.object))
        }
        _ => None,
    }
}
