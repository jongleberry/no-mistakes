use crate::postgres::sql_identifier_syntax::FileFacts;
use crate::postgres::{EmbeddedSqlFileFacts, EmbeddedSqlOptions};
use no_mistakes_core::ast::TokenKind as Kind;
use oxc_ast::ast::Program;
use std::{
    collections::{BTreeMap, BTreeSet},
    path::Path,
};
mod literals;
mod reasons;
mod site;
mod tokens;
mod values;
pub(super) use reasons::reason;
use tokens::canonical_js_token;

type Span = (u32, u32);

#[derive(Default)]
pub(crate) struct CallFingerprints {
    pub(super) calls: BTreeMap<Span, String>,
    /// Calls that take their SQL from a name: the call together with the name's local values,
    /// and whether any value is more than fixed text. A parameter or an import has no local
    /// value and counts as more than fixed text.
    pub(super) values: BTreeMap<Span, (String, bool)>,
    pub(super) reasons: BTreeMap<Span, String>,
}

pub(crate) fn fingerprints(
    path: &Path,
    program: &Program<'_>,
    source: &str,
    embedded: &[(EmbeddedSqlOptions, EmbeddedSqlFileFacts)],
    low: Option<&FileFacts>,
) -> CallFingerprints {
    let spans = embedded
        .iter()
        .filter(|(_, file)| file.record_unproven_spans)
        .flat_map(|(_, file)| {
            file.call_spans
                .iter()
                .copied()
                .chain(file.ratchet_unproven.iter().flatten().map(|site| site.span))
                .chain(file.pending_relative.call_spans.values().copied())
                .chain(
                    file.pending_relative
                        .diagnostic_member_queries
                        .values()
                        .map(|site| site.span),
                )
        })
        .chain(low.iter().flat_map(|facts| {
            facts
                .profiles
                .iter()
                .flat_map(|(_, calls)| calls.iter().map(|call| call.span))
                .chain(
                    facts
                        .application_calls
                        .values()
                        .flat_map(|calls| calls.iter().map(|call| call.span)),
                )
                .chain(facts.literal_member_spans.iter().copied())
                .chain(facts.initializer_members.iter().map(|(span, _)| *span))
                .chain(facts.ratchet_members.iter().map(|(span, _, _)| *span))
        }))
        .collect::<BTreeSet<_>>();
    if spans.is_empty() {
        return CallFingerprints::default();
    }
    let mut values = values::collect(program, &spans);
    if let Some(facts) = low {
        values.retain(|span, values| {
            let inits = facts.ratchet_call_inits.get(span);
            inits.is_none_or(|inits| values.extend_past(inits))
        });
    }
    let init_spans: BTreeSet<Span> = low
        .iter()
        .flat_map(|facts| {
            facts
                .ratchet_call_inits
                .values()
                .flat_map(|inits| inits.iter().copied())
        })
        .chain(
            values
                .values()
                .flat_map(|values| values.spans.iter().copied()),
        )
        .collect();
    let literals = literals::collect(program, &spans, &init_spans);
    let reasons = reasons::collect(program, source, &spans);
    let (calls, values) = no_mistakes_core::ast::with_cached_tokens(path, program, |tokens| {
        let canonical_span = |span: Span| -> Vec<String> {
            let first = tokens.partition_point(|token| token.span().end <= span.0);
            let end = first + tokens[first..].partition_point(|token| token.span().start < span.1);
            let selected = &tokens[first..end];
            selected
                .iter()
                .enumerate()
                .filter_map(|(index, token)| {
                    let range = token.span();
                    if token.kind() == Kind::Comma
                        && selected
                            .get(index + 1)
                            .is_some_and(|next| match next.kind() {
                                Kind::RParen | Kind::RCurly => true,
                                Kind::RBrack => {
                                    index > 0
                                        && !matches!(
                                            selected[index - 1].kind(),
                                            Kind::LBrack | Kind::Comma
                                        )
                                }
                                _ => false,
                            })
                    {
                        return None;
                    }
                    let text = source.get(range.start as usize..range.end as usize)?;
                    Some(canonical_js_token(
                        token.kind(),
                        text,
                        range.start,
                        &literals,
                    ))
                })
                .collect()
        };
        let with_values = |span: Span, inits: &mut dyn Iterator<Item = Span>, unbound: bool| {
            let mut init_parts: Vec<Vec<String>> = inits.map(&canonical_span).collect();
            init_parts.sort();
            let mut parts = canonical_span(span);
            for init in init_parts {
                parts.push("=init=".to_string());
                parts.extend(init);
            }
            if unbound {
                parts.push("=unbound=".to_string());
            }
            no_mistakes_core::check_ratchet::fingerprint(parts)
        };
        let calls = spans
            .iter()
            .map(|&span| {
                let inits = low.and_then(|facts| facts.ratchet_call_inits.get(&span));
                let mut inits = inits.into_iter().flatten().copied();
                (span, with_values(span, &mut inits, false))
            })
            .collect();
        let values = values
            .iter()
            .map(|(&span, values)| {
                // Without a mark, the row of a parameter equals what earlier versions stored
                // for a local variable, and could cover new SQL.
                let unbound = values.spans.is_empty() || (values.past_low && values.unbound);
                let print = with_values(span, &mut values.spans.iter().copied(), unbound);
                (span, (print, values.dynamic))
            })
            .collect();
        (calls, values)
    })
    .unwrap_or_default();
    CallFingerprints {
        calls,
        values,
        reasons,
    }
}

#[doc(hidden)]
pub fn sql_fingerprint(sql: &str) -> String {
    no_mistakes_core::check_ratchet::fingerprint(
        no_mistakes_postgres_sql::parse::fingerprint_text::from_source(sql, false),
    )
}
