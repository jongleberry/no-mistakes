use crate::codebase::postgres::embedded::{
    CallSqlFragment, CallSqlFragmentAssembly, CallSqlPrefixEnd,
};
use crate::codebase::postgres::{EmbeddedSqlFileFacts, SqlByteOrigins, MAX_EMBEDDED_SQL_VARIANTS};
mod executed;

pub(super) struct Input<'a> {
    pub line: u32,
    pub original_line: u32,
    pub append_site: Option<u32>,
    pub sql: &'a str,
    pub binds: &'a [(u32, u32)],
    pub origins: &'a SqlByteOrigins,
    pub origin_start: usize,
    pub enumerated: bool,
    pub executor_lines: Vec<u32>,
    pub span: Option<(u32, u32)>,
}

pub(super) fn collect(file: &EmbeddedSqlFileFacts) -> Vec<Input<'_>> {
    let executed = executed::Executed::collect(file);
    let located = file.calls.iter().any(|call| !call.variants.is_empty());
    let mut appends = crate::fx::FxHashMap::<_, Option<&CallSqlFragment>>::default();
    for fragment in file.call_fragments.values().flatten() {
        if let Some(site) = fragment.append_site {
            appends
                .entry((site, fragment.sql.as_str()))
                .and_modify(|entry| {
                    if entry.is_some_and(|other| other.span != fragment.span) {
                        *entry = None;
                    }
                })
                .or_insert(Some(fragment));
        }
    }
    let mut out = Vec::new();
    for (index, fragment) in file.fragments.iter().enumerate() {
        let variants = file
            .fragment_variants
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        let append_site = file.fragment_sites.get(index).copied().flatten();
        if let Some(sql) = &fragment.sql_text {
            let append =
                append_site.and_then(|site| appends.get(&(site, sql.as_str())).copied().flatten());
            let origins = located
                .then(|| {
                    variants.iter().find(|variant| {
                        variant.sql_text == *sql
                            && variant.recovered_placeholder_positions
                                == fragment.recovered_placeholder_positions
                    })
                })
                .flatten()
                .map(|variant| &variant.sql_source_offsets)
                .or_else(|| append.map(|fragment| &fragment.source_origins))
                .unwrap_or(SqlByteOrigins::empty());
            out.push(Input {
                line: fragment.line,
                original_line: fragment.line,
                append_site,
                sql,
                binds: &fragment.recovered_placeholder_positions,
                origins,
                origin_start: 0,
                enumerated: false,
                executor_lines: Vec::new(),
                span: append.map(|fragment| fragment.span),
            });
        } else {
            out.extend(variants.iter().map(|variant| Input {
                line: variant.line,
                original_line: fragment.line,
                append_site,
                sql: &variant.sql_text,
                binds: &variant.recovered_placeholder_positions,
                origins: &variant.sql_source_offsets,
                origin_start: 0,
                enumerated: true,
                executor_lines: Vec::new(),
                span: None,
            }));
        }
    }
    out.retain(|fragment| !executed.contains(fragment));
    let mut by_fragment = crate::fx::FxHashMap::<_, usize>::default();
    let mut prefixes = crate::fx::FxHashMap::default();
    for (span, call) in file.call_spans.iter().zip(&file.calls) {
        let Some(fragments) = file.call_fragments.get(span) else {
            continue;
        };
        let mut alternatives = crate::fx::FxHashMap::<_, usize>::default();
        if fragments.len() > MAX_EMBEDDED_SQL_VARIANTS {
            for fragment in fragments {
                *alternatives.entry(alternative_group(fragment)).or_default() += 1;
            }
        }
        for fragment in fragments {
            if fragment.assembly == CallSqlFragmentAssembly::OpaqueConcatenation
                || alternatives
                    .get(&alternative_group(fragment))
                    .is_some_and(|count| *count > MAX_EMBEDDED_SQL_VARIANTS)
            {
                continue;
            }
            let Some(known_context) = &fragment.context_sql else {
                continue;
            };
            let follows_prefix = call
                .sql_text
                .as_ref()
                .is_some_and(|prefix| known_context.starts_with(prefix.as_str()));
            let inline_suffix = fragment.append_site.is_none()
                && fragment.span.0 > span.0
                && fragment.span.1 <= span.1;
            if fragment.deferred_append || !follows_prefix && !inline_suffix {
                continue;
            }
            let prefix = fragment.preceding_tokens.unwrap_or_else(|| {
                *prefixes
                    .entry(known_context.as_str())
                    .or_insert_with(|| CallSqlPrefixEnd::from_sql(known_context))
            });
            let Some(origin_start) = prefix.active_sql_start(&fragment.sql) else {
                continue;
            };
            let sql = &fragment.sql[origin_start..];
            if fragment.assembly == CallSqlFragmentAssembly::TrailingPiece
                && prefix != CallSqlPrefixEnd::WhitespaceBoundary
                && starts_in_identifier(sql)
            {
                continue;
            }
            let index = *by_fragment.entry((fragment.span, sql)).or_insert_with(|| {
                let index = out.len();
                out.push(Input {
                    line: fragment.line,
                    original_line: fragment.line,
                    append_site: fragment.append_site,
                    sql,
                    binds: &[],
                    origins: &fragment.source_origins,
                    origin_start,
                    enumerated: false,
                    executor_lines: Vec::new(),
                    span: Some(fragment.span),
                });
                index
            });
            let lines = &mut out[index].executor_lines;
            if lines.last() != Some(&call.line) {
                lines.push(call.line);
            }
        }
    }
    out
}

fn alternative_group(fragment: &CallSqlFragment) -> (u32, Option<(u32, u32)>) {
    (
        fragment.append_site.unwrap_or(fragment.span.0),
        (fragment.assembly == CallSqlFragmentAssembly::TrailingPiece).then_some(fragment.span),
    )
}

fn starts_in_identifier(sql: &str) -> bool {
    sql.starts_with(|character: char| {
        character.is_ascii_alphanumeric() || matches!(character, '_' | '$') || !character.is_ascii()
    })
}
