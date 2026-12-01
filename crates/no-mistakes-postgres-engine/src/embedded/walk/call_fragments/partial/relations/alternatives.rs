use super::super::super::MAX_PREFIX_BYTES;
use super::CallSqlFragment;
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
    let first_fragment = trace.fragments.len();
    for prefix in std::iter::once(context).chain(alternatives.iter().map(String::as_str)) {
        for relation in relations {
            let candidate = format!("{prefix}{relation}");
            if candidate.len() <= MAX_PREFIX_BYTES
                && next.len() < MAX_EMBEDDED_SQL_VARIANTS
                && !next.contains(&candidate)
            {
                next.push(candidate.clone());
            }
            let emitted = &trace.fragments[first_fragment..];
            if emitted.len() < MAX_EMBEDDED_SQL_VARIANTS
                && !emitted.iter().any(|fragment| fragment.sql == candidate)
            {
                trace.fragments.push(CallSqlFragment {
                    sql: candidate,
                    line,
                    span: (append_start, append_start),
                    context_sql: None,
                    append_site: Some(append_start),
                    deferred_append: false,
                    assembly: Default::default(),
                    source_origins: Default::default(),
                    preceding_tokens: None,
                    append_owner: None,
                });
            }
        }
    }
    trace.prefix = if next.len() == 1 { next.pop() } else { None };
    trace.alt_prefixes = next;
}
