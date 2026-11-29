use crate::embedded::{helpers::sentinel, CallSqlFragment};

pub(super) fn push_clean(
    out: &mut Vec<CallSqlFragment>,
    sql: String,
    line: u32,
    span: (u32, u32),
    context_sql: Option<&str>,
    append_site: Option<u32>,
) {
    if sql.trim().is_empty() || sql.contains('\0') || sentinel::contains(&sql) {
        return;
    }
    out.push(CallSqlFragment {
        sql,
        line,
        span,
        context_sql: context_sql.map(str::to_string),
        append_site,
        deferred_append: false,
        assembly: Default::default(),
        source_origins: Default::default(),
    });
}
