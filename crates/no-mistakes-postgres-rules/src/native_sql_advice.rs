use no_mistakes_postgres_engine::{
    EmbeddedSqlOptions, SqlObligationVerdict, SqlStatementFileFacts, SqlVerdictStatus,
};
use rustc_hash::FxHashMap;

pub trait AdvisorySink {
    fn record_sql_advisory(&self, verdict: SqlObligationVerdict);
}

pub fn record_parse_failures(
    facts: &(impl AdvisorySink + ?Sized),
    rule: &str,
    profile: &EmbeddedSqlOptions,
    file: &str,
    source: &str,
    statements: &SqlStatementFileFacts,
) {
    if !statements.parse_failed {
        return;
    }
    let advice = NativeSqlAdvice::new(source);
    for (_, line) in statements.parse_failure_sites() {
        advice.record(
            facts,
            rule,
            profile,
            file,
            line,
            "SQL could not be analyzed",
        );
    }
}

pub struct NativeSqlAdvice {
    starts: Vec<usize>,
    length: usize,
}

impl NativeSqlAdvice {
    pub fn new(source: &str) -> Self {
        Self {
            starts: std::iter::once(0)
                .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
                .collect(),
            length: source.len(),
        }
    }

    pub fn record(
        &self,
        facts: &(impl AdvisorySink + ?Sized),
        rule: &str,
        profile: &EmbeddedSqlOptions,
        file: &str,
        line: usize,
        reason: &str,
    ) {
        self.record_subcheck(
            facts,
            rule,
            profile,
            file,
            line,
            ("native-sql-parse", reason),
        );
    }

    pub fn record_subcheck(
        &self,
        facts: &(impl AdvisorySink + ?Sized),
        rule: &str,
        profile: &EmbeddedSqlOptions,
        file: &str,
        line: usize,
        (subcheck, reason): (&str, &str),
    ) {
        let index = line.saturating_sub(1).min(self.starts.len() - 1);
        let start = self.starts[index];
        let end = self.starts.get(index + 1).copied().unwrap_or(self.length);
        facts.record_sql_advisory(SqlObligationVerdict {
            profile: profile.clone(),
            rule: rule.into(),
            application: None,
            subcheck: subcheck.into(),
            file: file.into(),
            span: (start as u32, end as u32),
            status: SqlVerdictStatus::Abstain,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![reason.into()],
        });
    }
}

#[derive(Default)]
pub struct NativeSqlAdviceCache {
    by_file: FxHashMap<String, NativeSqlAdvice>,
}

impl NativeSqlAdviceCache {
    pub fn for_file(
        &mut self,
        file: &str,
        build: impl FnOnce() -> NativeSqlAdvice,
    ) -> &NativeSqlAdvice {
        self.by_file.entry(file.to_owned()).or_insert_with(build)
    }
}

#[cfg(test)]
mod tests;
