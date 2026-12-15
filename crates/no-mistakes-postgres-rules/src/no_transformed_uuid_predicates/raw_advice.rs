use super::{CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{SqlObligationVerdict, SqlVerdictStatus};

pub struct RawSqlAdvice {
    starts: Vec<usize>,
    length: usize,
}
impl RawSqlAdvice {
    pub fn new(source: &str) -> Self {
        Self {
            starts: std::iter::once(0)
                .chain(source.match_indices('\n').map(|(offset, _)| offset + 1))
                .collect(),
            length: source.len(),
        }
    }
    pub fn verdict(
        &self,
        opts: &CompiledOptions,
        file: &str,
        line: usize,
        reason: &str,
    ) -> SqlObligationVerdict {
        let index = line.saturating_sub(1).min(self.starts.len() - 1);
        let start = self.starts[index];
        let end = self.starts.get(index + 1).copied().unwrap_or(self.length);
        SqlObligationVerdict {
            profile: opts.embedded.clone(),
            rule: RULE_ID.into(),
            application: None,
            subcheck: "uuid-predicates".into(),
            file: file.into(),
            span: (start as u32, end as u32),
            status: SqlVerdictStatus::Abstain,
            advisory: true,
            evidence: None,
            known_prefix: None,
            helper_lines: Vec::new(),
            residual_reasons: vec![reason.into()],
        }
    }
}
