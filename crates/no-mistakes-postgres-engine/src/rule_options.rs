use anyhow::Result;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum UnanalyzableSqlMode {
    Fail,
    Ignore,
    Advise,
}

pub fn unanalyzable_sql_mode(rule: &str, value: &str) -> Result<UnanalyzableSqlMode> {
    match value.trim() {
        "" => Ok(UnanalyzableSqlMode::Fail),
        other if other.eq_ignore_ascii_case("fail") => Ok(UnanalyzableSqlMode::Fail),
        other if other.eq_ignore_ascii_case("ignore") => Ok(UnanalyzableSqlMode::Ignore),
        other if other.eq_ignore_ascii_case("advise") => Ok(UnanalyzableSqlMode::Advise),
        other => anyhow::bail!(
            "{rule}: unanalyzableSql must be `fail`, `ignore`, or `advise`, got `{other}`"
        ),
    }
}

/// Shared wording for rules that report an executed statement they cannot read.
pub fn unrecoverable_sql(problem: &str) -> String {
    format!(
        "{problem}; pass a SQL literal or trusted tagged template, or set unanalyzableSql: ignore"
    )
}

/// Shared wording for SQL text that was read but does not parse. A literal or a
/// tagged template would not change that.
pub fn unparsed_sql(problem: &str) -> String {
    format!("{problem}; rewrite it as parseable SQL, or set unanalyzableSql: ignore")
}

/// Parse `unanalyzableSql`: empty/`fail` fail closed, `ignore`/`advise` do not.
pub fn fail_unanalyzable_sql(rule: &str, value: &str) -> Result<bool> {
    Ok(unanalyzable_sql_mode(rule, value)? == UnanalyzableSqlMode::Fail)
}

#[cfg(test)]
mod tests;
