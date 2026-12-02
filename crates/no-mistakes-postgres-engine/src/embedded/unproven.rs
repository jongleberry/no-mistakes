use super::EmbeddedSqlFileFacts;
use oxc_span::Span;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnprovenMemberQuery {
    pub span: (u32, u32),
    pub line: u32,
    pub receiver: String,
    pub recovered_sql: Vec<String>,
}

impl UnprovenMemberQuery {
    pub(super) fn from_call(
        call: Span,
        receiver: Span,
        source: &str,
        recovered: &super::EmbeddedSqlCall,
        retain_sql: bool,
    ) -> Option<Self> {
        let mut sql = recovered
            .sql_text
            .iter()
            .chain(recovered.variants.iter().map(|variant| &variant.sql_text))
            .filter(|sql| has_diagnostic_leading_statement(sql));
        let first = sql.next()?;
        Some(Self {
            span: (call.start, call.end),
            line: recovered.line,
            receiver: source[receiver.start as usize..receiver.end as usize].to_owned(),
            recovered_sql: if retain_sql {
                std::iter::once(first).chain(sql).cloned().collect()
            } else {
                Vec::new()
            },
        })
    }
}

#[doc(hidden)]
pub fn has_diagnostic_leading_statement(sql: &str) -> bool {
    super::walk::scope::has_diagnostic_leading_statement(sql)
}

/// Keep a span unless every rule that shares this profile suppresses its line.
///
/// An empty rule list is a direct extract, not a vacuous suppression.
pub fn keep_unproven_span(source: &str, span: (u32, u32), rule_ids: &[String]) -> bool {
    if rule_ids.is_empty() {
        return true;
    }
    let line = no_mistakes_ts_facts::syntax_helpers::byte_offset_to_line(source, span.0 as usize);
    !rule_ids
        .iter()
        .all(|rule_id| crate::hooks::has_matching_disable_directive(source, line, rule_id))
}

pub fn retain_unproven_spans(facts: &mut EmbeddedSqlFileFacts, source: &str) {
    if let Some(sites) = &mut facts.ratchet_unproven {
        sites.extend(facts.unproven_member_queries.iter().cloned());
    }
    let rule_ids = facts.postgres_rule_ids.clone();
    facts
        .unproven_member_queries
        .retain(|site| keep_unproven_span(source, site.span, &rule_ids));
}
