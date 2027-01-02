//! Direct SQL inside destructured `{ query }` callbacks of transactions
//! opened in this file, plus running the opened-transaction walk before the
//! main AST walk so local callback summaries are populated.

use super::super::ScopeVisitor;
use super::body::{BodyWalker, ModuleContext};
use super::{ExecutorOrigin, ExecutorSlot, InventoryEffect, InventoryHelper, InventoryHelpers};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use crate::fx::{FxHashMap, FxHashSet};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Program, TaggedTemplateExpression};
use oxc_span::GetSpan;

pub(in crate::embedded::walk) struct OpenedWalk {
    pub(super) effects: Vec<InventoryEffect>,
    pub(super) left_slots: FxHashMap<((u32, u32), ExecutorSlot), bool>,
    pub(super) opened_sql: Vec<(u32, u32)>,
}

impl ScopeVisitor<'_> {
    pub(in crate::embedded::walk) fn prepare_opened_walk<'a>(
        &mut self,
        program: &'a Program<'a>,
    ) -> Option<OpenedWalk> {
        if !self.executor_options.track_transaction_helpers || self.scoped.transactions.is_empty() {
            return None;
        }
        // A transaction-typed parameter belongs to a helper, which its callers summarize.
        let opened: FxHashSet<u32> = self
            .scoped
            .transactions
            .values()
            .flatten()
            .map(|span| span.start)
            .filter(|start| {
                self.scoped.transaction_callbacks.contains(start)
                    || !self.scoped.transaction_parameters.contains(start)
            })
            .collect();
        // Only `UnreadUse` effects depend on dropped results, and none is a gap.
        let unused_results = FxHashSet::default();
        let derived = super::opened_derived::derived_names(program, &opened);
        // The same tables as a helper summary, so what is quiet there is quiet here.
        let openers = super::library_statements::openers(program, self.executor_options);
        let ctx = ModuleContext {
            errors: &FxHashSet::default(),
            openers: &openers,
            library_statements: &self.inventory_helpers.library_statements,
            value_uses: &self.inventory_helpers.value_uses,
            identity_stores: &self.inventory_helpers.identity_stores,
            executor_bindings: self.bindings,
            imported_namespaces: &self.constant_namespaces,
            library: &self.inventory_helpers.library,
            opened: &opened,
            module_objects: &self.inventory_helpers.module_objects,
            object_changes: &self.inventory_helpers.object_changes,
            derived: &derived,
            unused_results: &unused_results,
            sql_names: &self.inventory_helpers.sql_names,
        };
        let mut scratch = InventoryHelpers::default();
        let mut walker = BodyWalker {
            ctx: &ctx,
            out: &mut scratch,
            helper: InventoryHelper::default(),
            scopes: vec![FxHashMap::default()],
            own_scope_index: 0,
            rest_name: None,
            nested_fn_depth: 0,
        };
        walker.walk_statements(&program.body);
        let effects = walker.helper.effects;
        let in_destructured = |span: &(u32, u32)| {
            scratch
                .opened_destructured_cbs
                .iter()
                .any(|cb| cb.0 <= span.0 && span.1 <= cb.1)
        };
        let gapped_spans: FxHashSet<(u32, u32)> = effects
            .iter()
            .filter_map(|effect| match effect {
                InventoryEffect::Unresolved { call_span, .. }
                | InventoryEffect::MemberRead { call_span, .. }
                | InventoryEffect::ForwardCall {
                    call_span,
                    callee: None,
                    ..
                } => Some(*call_span),
                _ => None,
            })
            .collect();
        for effect in &effects {
            // Mark only possible handoffs. The ordinary visit has the actual
            // callee, including local aliases, even for a deferred invocation.
            if let InventoryEffect::ForwardCall { call_span, .. }
            | InventoryEffect::Unresolved { call_span, .. } = effect
            {
                self.inventory_helpers
                    .call_names
                    .entry(*call_span)
                    .or_default();
            }
            if let Some((span, _, Some(callee), slot)) = super::opened_calls::option_call(effect) {
                if !gapped_spans.contains(&span) && !callee.library(&self.inventory_helpers.library)
                {
                    self.member_query_proof
                        .opened_forwarded
                        .entry(span)
                        .or_default()
                        .push(slot.clone());
                }
            }
        }
        for effect in &effects {
            if let InventoryEffect::DirectSql {
                origin: ExecutorOrigin::ParamProp(_, prop),
                call_span,
            } = effect
            {
                if prop == "query" && in_destructured(call_span) {
                    self.inventory_helpers
                        .opened_destructured_sql
                        .insert(*call_span);
                }
            }
        }
        for (start, helper) in scratch.scoped {
            for effect in &helper.effects {
                if let InventoryEffect::DirectSql { call_span, .. } = effect {
                    self.inventory_helpers
                        .queries
                        .entry(*call_span)
                        .or_default();
                }
            }
            self.inventory_helpers.scoped.entry(start).or_insert(helper);
        }
        self.inventory_helpers.repeated.extend(scratch.repeated);
        self.inventory_helpers.imports.extend(scratch.imports);
        Some(OpenedWalk {
            effects,
            left_slots: scratch.left_slots,
            opened_sql: scratch.opened_sql,
        })
    }

    pub(in crate::embedded::walk) fn record_opened_destructured_sql(
        &mut self,
        call: &CallExpression<'_>,
    ) {
        let span = (call.span.start, call.span.end);
        let callee_span = unwrap_ts_wrappers(&call.callee).span();
        let callee_name =
            self.source[callee_span.start as usize..callee_span.end as usize].to_owned();
        super::super::resolve::push_confirmed_at(self, call, callee_name, 0);
        let owner = self.enclosing_transaction(span.0);
        let recorded = self.calls.last_mut().expect("pushed call");
        recorded.transaction_id = recorded.transaction_id.or(owner);
    }

    pub(in crate::embedded::walk) fn record_opened_destructured_tag(
        &mut self,
        tag: &TaggedTemplateExpression<'_>,
        sql: String,
    ) {
        if self.track_order {
            self.confirmed_order.push(self.next_seq);
        }
        self.next_seq += 1;
        let span = tag.tag.span();
        let range = (tag.span.start, tag.span.end);
        self.calls.push(EmbeddedSqlCall {
            line: byte_offset_to_line(self.source, tag.span.start as usize),
            callee: self.source[span.start as usize..span.end as usize].to_owned(),
            sql_text: Some(sql),
            kind: EmbeddedSqlKind::Inline,
            execution_range: range,
            transaction_id: self.enclosing_transaction(range.0),
            ..Default::default()
        });
        self.call_spans.push(range);
    }
}
