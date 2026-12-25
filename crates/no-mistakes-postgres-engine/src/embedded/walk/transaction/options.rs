use super::super::ScopeVisitor;
use crate::embedded::EmbeddedSqlCall;
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{CallExpression, Expression, IdentifierReference};
mod candidates;
mod receiver;
mod spread;
mod state;
pub(in crate::embedded::walk) use receiver::receiver;
pub(super) use receiver::{receiver_with_property, value_receiver};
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
