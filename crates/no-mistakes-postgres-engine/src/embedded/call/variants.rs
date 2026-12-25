use super::super::SqlByteOrigins;
use super::{EmbeddedSqlCall, EmbeddedSqlKind, EmbeddedSqlSourcePosition};
use std::borrow::Cow;

/// Default variant budget; append exploration also retains every singleton.
pub const MAX_EMBEDDED_SQL_VARIANTS: usize = 16;

/// One alternative per entry of an imported frozen object record.
pub const MAX_FROZEN_OBJECT_SQL_VARIANTS: usize = 64;

/// One complete alternative, with its own physical origin and generated binds.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EmbeddedSqlVariant {
    pub sql_text: String,
    /// Physical source byte origin for each byte of `sql_text`.
    pub sql_source_offsets: SqlByteOrigins,
    #[doc(hidden)]
    pub invocations: super::super::site_identity::Invocations,
    pub line: u32,
    pub sql_source_positions: Vec<EmbeddedSqlSourcePosition>,
    pub recovered_placeholder_positions: Vec<(u32, u32)>,
    /// Private append occurrences that contributed SQL to this alternative.
    #[doc(hidden)]
    pub append_sites: Vec<u32>,
    #[doc(hidden)]
    pub first_append_offset: Option<usize>,
    /// Feasible outcomes remain beyond a site cap, sampled loop, or opaque interpolation.
    #[doc(hidden)]
    pub variants_truncated: bool,
    /// An interpolation read a member of a local const object that is mutated elsewhere.
    #[doc(hidden)]
    pub poisoned_member: bool,
    #[doc(hidden)]
    pub closed_domain: bool,
    /// Filled from a parameter type annotation, not a runtime value.
    #[doc(hidden)]
    pub type_annotation: bool,
}

impl EmbeddedSqlVariant {
    #[doc(hidden)]
    pub fn push_unique(values: &mut Vec<Self>, value: Self) {
        let index = values
            .iter()
            .position(|other| {
                other.sql_text == value.sql_text
                    && other.sql_source_offsets == value.sql_source_offsets
                    && other.line == value.line
                    && other.sql_source_positions == value.sql_source_positions
                    && other.recovered_placeholder_positions
                        == value.recovered_placeholder_positions
            })
            .unwrap_or_else(|| {
                values.push(value.clone());
                values.len() - 1
            });
        values[index].first_append_offset = values[index]
            .first_append_offset
            .zip(value.first_append_offset)
            .map(|(left, right)| left.max(right));
        values[index].variants_truncated |= value.variants_truncated;
        values[index].poisoned_member |= value.poisoned_member;
        values[index].closed_domain &= value.closed_domain;
        values[index].type_annotation |= value.type_annotation;
        for site in value.append_sites {
            if !values[index].append_sites.contains(&site) {
                values[index].append_sites.push(site);
            }
        }
    }
}

impl EmbeddedSqlCall {
    /// Whether the sole complete version mirrors the legacy raw SQL fields.
    /// Keep this source presentation for diagnostics while retaining the
    /// variant's occurrence provenance for consumers that need it.
    #[doc(hidden)]
    pub fn mirrors_single_variant(&self) -> bool {
        let [variant] = self.variants.as_slice() else {
            return false;
        };
        self.kind != EmbeddedSqlKind::Dynamic
            && !variant.variants_truncated
            && self.sql_text.as_deref() == Some(variant.sql_text.as_str())
            && self.recovered_placeholder_positions == variant.recovered_placeholder_positions
    }

    #[doc(hidden)]
    pub fn source_offset_at_sql_offset(&self, offset: usize) -> Option<usize> {
        self.variants
            .first()
            .map_or_else(
                || {
                    self.sql_source_offsets
                        .get(offset)
                        .filter(|offset| *offset != 0)
                },
                |variant| variant.sql_source_offsets.get(offset),
            )
            .map(|offset| offset as usize)
    }
    #[doc(hidden)]
    pub fn source_offset_at_sql_position(
        &self,
        sql: &str,
        line: usize,
        column: usize,
    ) -> Option<usize> {
        let mut current = (1, 1);
        for (offset, character) in sql.char_indices() {
            if current == (line, column) {
                return self.source_offset_at_sql_offset(offset);
            }
            if character == '\n' {
                current = (current.0 + 1, 1);
            } else {
                current.1 += 1;
            }
        }
        None
    }
    /// Project prepared alternatives internally without creating public call sites.
    #[doc(hidden)]
    pub fn statement_calls(&self) -> impl Iterator<Item = Cow<'_, Self>> + Clone {
        let mirrored = self.mirrors_single_variant();
        std::iter::once(Cow::Borrowed(self))
            .take(usize::from(self.variants.is_empty() || mirrored))
            .chain(
                self.variants
                    .iter()
                    .filter(move |_| !mirrored)
                    .enumerate()
                    .map(|(index, variant)| {
                        Cow::Owned(Self {
                            lock_scope_analysis: self.lock_scope_analysis,
                            track_share_lock_writes: self.track_share_lock_writes,
                            track_redundant_prelocks: self.track_redundant_prelocks,
                            next_discarded_query: self.next_discarded_query,
                            stable_prelock_parameters: self.stable_prelock_parameters.clone(),
                            helper_definition: self.helper_definition,
                            lock_helper: self.lock_helper.clone(),
                            local_lock_helper_offset: self.local_lock_helper_offset,
                            candidate_transactions: self.candidate_transactions.clone(),
                            transaction_id: self.transaction_id,
                            caller_transaction_id: self.caller_transaction_id,
                            transaction_line: self.transaction_line,
                            transaction_isolation: self.transaction_isolation,
                            executor_transaction_known: self.executor_transaction_known,
                            execution_unconditional: self.execution_unconditional,
                            execution_awaited: self.execution_awaited,
                            execution_loop: self.execution_loop,
                            execution_scope: self.execution_scope,
                            origin_range: self.origin_range,
                            execution_range: self.execution_range,
                            await_ranges: self.await_ranges.clone(),
                            execution_escaped: self.execution_escaped,
                            result_type_range: self.result_type_range,
                            callback_transport: self.callback_transport,
                            lock_helper_origin: self.lock_helper_origin,
                            execution_try: self.execution_try,
                            bound_parameters: self.bound_parameters.clone(),
                            bound_value_origins: self.bound_value_origins.clone(),
                            bound_value_sql: self.bound_value_sql.clone(),
                            line: self.line,
                            callee: self.callee.clone(),
                            sql_text: Some(variant.sql_text.clone()),
                            kind: if variant.variants_truncated {
                                EmbeddedSqlKind::Dynamic
                            } else {
                                EmbeddedSqlKind::Composed
                            },
                            declaration_line: Some(variant.line),
                            sql_source_positions: variant.sql_source_positions.clone(),
                            sql_source_offsets: SqlByteOrigins::default(),
                            recovered_placeholder_positions: variant
                                .recovered_placeholder_positions
                                .clone(),
                            variants: vec![variant.clone()],
                            poisoned_member: variant.poisoned_member,
                            deferred_template: None,
                            identifier_members: self
                                .identifier_members
                                .get(index)
                                .cloned()
                                .into_iter()
                                .collect(),
                            identifier_failure: self.identifier_failure.clone(),
                            unproven_receiver_evidence: self.unproven_receiver_evidence.clone(),
                            forms_limit_exceeded: self.forms_limit_exceeded,
                        })
                    }),
            )
    }
    #[doc(hidden)]
    pub fn variants_truncated(&self) -> bool {
        self.variants
            .iter()
            .any(|variant| variant.variants_truncated)
    }
    #[doc(hidden)]
    pub fn is_unanalyzable(&self) -> bool {
        self.kind == EmbeddedSqlKind::Dynamic
            && (self.variants.is_empty() || self.variants_truncated())
    }
}
