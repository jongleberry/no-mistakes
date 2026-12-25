mod boundary;
pub(in crate::embedded::walk::transaction) use boundary::end_alias;
pub(in crate::embedded::walk) use boundary::{callable, transaction_alias};

use super::{receiver_with_property, value_receiver, EmbeddedSqlCall, ScopeVisitor};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::unwrap_ts_wrappers;
use oxc_ast::ast::{BindingPattern, Expression, IdentifierReference, VariableDeclarator};
use std::{cell::RefCell, num::NonZeroU32};

#[derive(Clone)]
pub(in crate::embedded::walk) struct Captured {
    name: String,
    callable: bool,
    identity: NonZeroU32,
    owner: Option<u32>,
    transaction_id: u32,
    transaction_line: Option<u32>,
}

#[derive(Default)]
pub(in crate::embedded::walk) struct State {
    pub(in crate::embedded::walk) completed: super::super::super::transaction_flow::Completed,
    pub(in crate::embedded::walk) if_depth: usize,
    pub(in crate::embedded::walk) suspended: usize,
    pub(super) candidates: super::candidates::State,
    pub(super) objects: FxHashMap<NonZeroU32, Captured>,
    pub(super) inventory_objects: FxHashMap<NonZeroU32, Vec<(Captured, String)>>,
    aliases: FxHashMap<NonZeroU32, Captured>,
    pub(super) reads: RefCell<FxHashSet<u32>>,
    pub(super) option_receiver_reads: RefCell<FxHashSet<u32>>,
    pub(in crate::embedded::walk) caller_transaction_reads: RefCell<FxHashSet<u32>>,
    pub(in crate::embedded::walk) mutated: FxHashSet<NonZeroU32>,
    pub(in crate::embedded::walk) helper_ended_transactions: Vec<NonZeroU32>,
}

fn owner(visitor: &ScopeVisitor<'_>) -> Option<u32> {
    visitor.member_query_proof.function_ids.last().copied()
}

impl Captured {
    pub(super) fn apply(&self, fact: &mut EmbeddedSqlCall) {
        fact.transaction_id = Some(self.transaction_id);
        fact.transaction_line = self.transaction_line;
        fact.executor_transaction_known = true;
    }

    pub(super) fn valid(&self, visitor: &ScopeVisitor<'_>) -> bool {
        !visitor.transaction_options.mutated.contains(&self.identity) && self.in_scope(visitor)
    }

    pub(super) fn in_scope(&self, visitor: &ScopeVisitor<'_>) -> bool {
        self.owner == owner(visitor)
            && visitor.scopes.iter().any(|scope| {
                scope
                    .get(&self.name)
                    .and_then(|binding| binding.value_identity)
                    == Some(self.identity)
            })
    }
}

pub(super) fn captured(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
) -> Option<(Captured, bool)> {
    let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
        return None;
    };
    let identity = visitor.lookup(id.name.as_str())?.value_identity?;
    if let Some(captured) = visitor.transaction_options.aliases.get(&identity) {
        return captured.valid(visitor).then(|| (captured.clone(), true));
    }
    let mut fact = EmbeddedSqlCall::default();
    super::super::annotate_receiver(visitor, expression, id.span.start, &mut fact);
    super::super::annotate_pending_receiver(visitor, expression, &mut fact);
    let tx_id = fact.transaction_id?;
    Some((
        Captured {
            name: id.name.to_string(),
            callable: false,
            identity,
            owner: owner(visitor),
            transaction_id: tx_id,
            transaction_line: fact.transaction_line,
        },
        fact.executor_transaction_known,
    ))
}

pub(super) fn alias(
    visitor: &ScopeVisitor<'_>,
    expression: &Expression<'_>,
    fact: &mut EmbeddedSqlCall,
) -> bool {
    if visitor.transaction_options.aliases.is_empty() {
        return false;
    }
    let Expression::Identifier(id) = unwrap_ts_wrappers(expression) else {
        return false;
    };
    let Some(identity) = visitor
        .lookup(id.name.as_str())
        .and_then(|binding| binding.value_identity)
    else {
        return false;
    };
    let Some(captured) = visitor.transaction_options.aliases.get(&identity) else {
        return false;
    };
    if captured.valid(visitor) {
        captured.apply(fact);
    }
    true
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn mutate_transaction_receiver(
        &mut self,
        expression: &Expression<'_>,
    ) {
        boundary::mutate(self, expression);
    }

    pub(in crate::embedded::walk) fn note_transaction_options(
        &mut self,
        declaration: &VariableDeclarator<'_>,
        copied: Option<Captured>,
    ) {
        if !self.executor_options.track_transaction_helpers || !self.declaring_const {
            return;
        }
        let (BindingPattern::BindingIdentifier(name), Some(init)) =
            (&declaration.id, &declaration.init)
        else {
            return;
        };
        let Some(identity) = self
            .lookup(name.name.as_str())
            .and_then(|binding| binding.value_identity)
        else {
            return;
        };
        if let Some(copied) = copied {
            self.transaction_options.objects.insert(identity, copied);
        } else if let Expression::ObjectExpression(object) = unwrap_ts_wrappers(init) {
            if self.executor_options.preserve_sql_receiver_identity {
                boundary::note_inventory_object(self, identity, object);
            }
            let Some(Some((_, value))) = receiver_with_property(
                self,
                init,
                &self.executor_options.executor_option_properties,
            ) else {
                return;
            };
            if let Some((captured, true)) = captured(self, value) {
                self.transaction_options.objects.insert(identity, captured);
            }
        } else if let Some(value) = value_receiver(self, init) {
            if let Some((mut captured, true)) = captured(self, value) {
                captured.callable |= matches!(
                    unwrap_ts_wrappers(init),
                    Expression::StaticMemberExpression(_)
                );
                self.transaction_options.aliases.insert(identity, captured);
            }
        }
    }

    pub(in crate::embedded::walk) fn invalidate_inventory_object(&mut self, name: &str) {
        if self.transaction_options.inventory_objects.is_empty() {
            return;
        }
        if let Some(identity) = self.lookup(name).and_then(|b| b.value_identity) {
            self.transaction_options.inventory_objects.remove(&identity);
        }
    }

    pub(in crate::embedded::walk) fn poison_transaction_options(
        &mut self,
        id: &IdentifierReference<'_>,
    ) {
        if self.transaction_options.objects.is_empty()
            || self
                .transaction_options
                .reads
                .borrow_mut()
                .remove(&id.span.start)
        {
            return;
        }
        if let Some(identity) = self.lookup(id.name.as_str()).and_then(|b| b.value_identity) {
            self.transaction_options.objects.remove(&identity);
        }
    }
}
