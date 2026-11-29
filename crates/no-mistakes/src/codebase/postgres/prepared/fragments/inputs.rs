use crate::codebase::postgres::{EmbeddedSqlFileFacts, SqlByteOrigins};
mod executed;

pub(super) struct Input<'a> {
    pub line: u32,
    pub original_line: u32,
    pub append_site: Option<u32>,
    pub sql: &'a str,
    pub binds: &'a [(u32, u32)],
    pub origins: &'a SqlByteOrigins,
    pub enumerated: bool,
    pub call_fallback: bool,
}

pub(super) fn collect(file: &EmbeddedSqlFileFacts) -> Vec<Input<'_>> {
    let executed = executed::Executed::collect(file);
    let located = file.calls.iter().any(|call| !call.variants.is_empty());
    let mut out = Vec::new();
    for (index, fragment) in file.fragments.iter().enumerate() {
        let variants = file
            .fragment_variants
            .get(index)
            .map(Vec::as_slice)
            .unwrap_or_default();
        if let Some(sql) = &fragment.sql_text {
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
                .unwrap_or(SqlByteOrigins::empty());
            out.push(Input {
                line: fragment.line,
                original_line: fragment.line,
                append_site: file.fragment_sites.get(index).copied().flatten(),
                sql,
                binds: &fragment.recovered_placeholder_positions,
                origins,
                enumerated: false,
                call_fallback: false,
            });
        } else {
            out.extend(variants.iter().map(|variant| Input {
                line: variant.line,
                original_line: fragment.line,
                append_site: file.fragment_sites.get(index).copied().flatten(),
                sql: &variant.sql_text,
                binds: &variant.recovered_placeholder_positions,
                origins: &variant.sql_source_offsets,
                enumerated: true,
                call_fallback: false,
            }));
        }
    }
    out.retain(|fragment| !executed.contains(fragment));
    let mut seen = crate::fx::FxHashSet::default();
    for (span, call) in file.call_spans.iter().zip(&file.calls) {
        let Some(fragments) = file.call_fragments.get(span) else {
            continue;
        };
        out.extend(fragments.iter().filter_map(|fragment| {
            let known_context = fragment.context_sql.as_ref()?;
            let follows_prefix = call
                .sql_text
                .as_ref()
                .is_some_and(|prefix| known_context.starts_with(prefix.as_str()));
            let inline_suffix = fragment.append_site.is_none()
                && fragment.span.0 > span.0
                && fragment.span.1 <= span.1;
            if fragment.deferred_append || !follows_prefix && !inline_suffix {
                return None;
            }
            seen.insert((fragment.span, fragment.sql.as_str()))
                .then_some(Input {
                    line: fragment.line,
                    original_line: fragment.line,
                    append_site: fragment.append_site,
                    sql: &fragment.sql,
                    binds: &[],
                    origins: SqlByteOrigins::empty(),
                    enumerated: false,
                    call_fallback: true,
                })
        }));
    }
    out
}
