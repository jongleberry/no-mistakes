use super::{relation_prefix, CallSqlFragment};
use crate::embedded::MAX_EMBEDDED_SQL_VARIANTS;

pub(super) fn extend(
    trace: &mut super::super::super::BuilderTrace,
    context: &str,
    relations: &[String],
    append_start: u32,
    line: u32,
) {
    let alternatives = std::mem::take(&mut trace.alt_prefixes);
    let mut next = Vec::new();
    for prefix in std::iter::once(context).chain(alternatives.iter().map(String::as_str)) {
        for relation in relations {
            if let Some(candidate) = relation_prefix(prefix, relation) {
                if next.len() >= MAX_EMBEDDED_SQL_VARIANTS || next.contains(&candidate) {
                    continue;
                }
                trace.fragments.push(CallSqlFragment {
                    sql: candidate.clone(),
                    line,
                    span: (append_start, append_start),
                    context_sql: None,
                    append_site: Some(append_start),
                });
                next.push(candidate);
            }
        }
    }
    trace.prefix = if next.len() == 1 { next.pop() } else { None };
    trace.alt_prefixes = next;
}
