use super::super::{classify_init, ScopeVisitor};
use crate::embedded::{EmbeddedSqlCall, EmbeddedSqlKind};
use no_mistakes_ts_facts::syntax_helpers::{byte_offset_to_line, unwrap_ts_wrappers};
use oxc_ast::ast::{CallExpression, Expression};

pub(super) fn legacy_executor_call(
    visitor: &ScopeVisitor<'_>,
    call: &CallExpression<'_>,
    callee: String,
    argument: Option<&Expression<'_>>,
) -> EmbeddedSqlCall {
    let line = byte_offset_to_line(visitor.source, call.span.start as usize);
    let Some(argument) = argument else {
        return EmbeddedSqlCall {
            variants: Vec::new(),
            line,
            callee,
            sql_text: None,
            kind: EmbeddedSqlKind::Dynamic,
            declaration_line: None,
            sql_source_positions: Vec::new(),
            recovered_placeholder_positions: Vec::new(),
            ..Default::default()
        };
    };
    match unwrap_ts_wrappers(argument) {
        Expression::Identifier(ident) => {
            let mut binding = visitor.lookup(ident.name.as_str());
            if binding.is_none() && visitor.executor_options.track_transaction_helpers {
                if let Some(sql) =
                    super::super::super::imported::constants::appended_identifier(visitor, ident)
                {
                    return EmbeddedSqlCall {
                        line,
                        callee,
                        sql_text: Some(sql),
                        kind: EmbeddedSqlKind::ImmutableLocal,
                        ..Default::default()
                    };
                }
            }
            let (sql_text, recovered_placeholder_positions) = binding
                .as_ref()
                .and_then(|binding| binding.sql.clone())
                .map(crate::embedded::placeholders::publish_placeholders_with_positions)
                .map_or_else(
                    || (None, Vec::new()),
                    |(sql, positions)| (Some(sql), positions),
                );
            let variants = binding
                .as_mut()
                .filter(|binding| {
                    binding.kind == EmbeddedSqlKind::Composed
                        && !visitor.append_crosses_function(ident.name.as_str())
                })
                .map(|binding| super::variants::publish(binding.variants.take(), binding.kind))
                .unwrap_or_default();
            let sql_source_offsets =
                super::super::exact_origins::binding(visitor, argument, binding.as_ref());
            EmbeddedSqlCall {
                variants,
                line,
                callee,
                sql_text,
                kind: binding
                    .as_ref()
                    .map_or(EmbeddedSqlKind::Dynamic, |binding| binding.kind),
                sql_source_positions: binding
                    .as_ref()
                    .map(|binding| binding.sql_source_positions.clone())
                    .unwrap_or_default(),
                recovered_placeholder_positions,
                sql_source_offsets,
                declaration_line: binding.map(|binding| binding.line),
                ..Default::default()
            }
        }
        _ => {
            let (sql, kind) = classify_init(argument, true, visitor);
            let mut sql_source_offsets = Vec::new();
            let mut sql_source_positions =
                super::super::compose::helper_provenance(argument, visitor)
                    .map(|provenance| {
                        sql_source_offsets = super::super::rewrite_origins(
                            &provenance.sql,
                            &provenance.origins,
                            0,
                            true,
                        );
                        provenance.positions
                    })
                    .or_else(|| {
                        super::super::compose::parameter_source_positions(argument, visitor)
                    })
                    .unwrap_or_else(|| {
                        super::super::super::super::source_positions::for_spliced_expression(
                            argument,
                            visitor.source,
                            call.span.start as usize,
                            line,
                            sql.as_deref(),
                            &visitor.literal_objects.expansions.borrow(),
                        )
                    });
            if let Some(positions) = sql
                .as_deref()
                .filter(|_| sql_source_positions.is_empty())
                .and_then(|text| {
                    super::super::compose::binding_source_positions(argument, visitor, text)
                })
            {
                sql_source_positions = positions;
            }
            if let Some(positions) = sql
                .as_deref()
                .filter(|_| sql_source_positions.is_empty())
                .and_then(|text| {
                    super::super::compose::append_chain_source_positions(argument, visitor, text)
                })
            {
                sql_source_positions = positions;
            }
            if let Some(text) = sql.as_deref() {
                super::super::compose::pin_closed_join(
                    argument,
                    visitor,
                    text,
                    line,
                    &mut sql_source_positions,
                );
            }
            super::super::exact_origins::fill(
                visitor,
                argument,
                sql.as_deref(),
                (line, &sql_source_positions, &mut sql_source_offsets),
            );
            let (sql_text, recovered_placeholder_positions) = sql
                .map(crate::embedded::placeholders::publish_placeholders_with_positions)
                .map_or_else(
                    || (None, Vec::new()),
                    |(sql, positions)| (Some(sql), positions),
                );
            EmbeddedSqlCall {
                variants: Vec::new(),
                line,
                callee,
                sql_text,
                kind: if kind == EmbeddedSqlKind::ImmutableLocal {
                    EmbeddedSqlKind::Inline
                } else {
                    kind
                },
                declaration_line: None,
                sql_source_positions,
                sql_source_offsets: sql_source_offsets.into(),
                recovered_placeholder_positions,
                ..Default::default()
            }
        }
    }
}
