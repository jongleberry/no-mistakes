use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
mod skipped_statements;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "sql_verdicts/tests.rs"]
mod tests;

impl CheckFactMap {
    pub fn record_sql_verdict(&self, mut verdict: SqlObligationVerdict) {
        if let Some(sink) = &self.sql_verdicts {
            verdict.application = self.sql_application.clone();
            sink.lock().unwrap().push(verdict);
        }
    }

    pub fn sql_verdicts(&self) -> Vec<SqlObligationVerdict> {
        let verdicts = self
            .sql_verdicts
            .as_ref()
            .map(|sink| sink.lock().unwrap().clone())
            .unwrap_or_default();
        self.sorted_with_advisories(verdicts)
    }

    /// The runner has joined all rule tasks. Move its private rows into the
    /// report, preserving the snapshot behavior of any surviving shared view.
    pub(crate) fn finish_sql_verdicts(
        &mut self,
    ) -> (Vec<SqlObligationVerdict>, BTreeMap<String, usize>) {
        let Some(sink) = self.sql_verdicts.as_mut().and_then(Arc::get_mut) else {
            return (self.sql_verdicts(), self.sql_skipped_statements());
        };
        let verdicts = std::mem::take(sink.get_mut().unwrap());
        // Regular verdicts can themselves be advisory. Only the independent
        // advisory sink is excluded from executor recovery counts.
        let skipped = no_mistakes_postgres_engine::check_analysis::skipped_statements(&verdicts);
        let mut rows = self.sorted_with_advisories(verdicts);
        // Do not keep the collector's unused growth capacity in CheckResults.
        rows.shrink_to_fit();
        (rows, skipped)
    }

    fn sorted_with_advisories(
        &self,
        mut verdicts: Vec<SqlObligationVerdict>,
    ) -> Vec<SqlObligationVerdict> {
        if let Some(sink) = self.sql_advisories.get() {
            let advisories = sink.lock().unwrap();
            verdicts.reserve_exact(advisories.len());
            verdicts.extend(advisories.iter().cloned());
        }
        no_mistakes_postgres_engine::check_analysis::sort_verdicts(&mut verdicts);
        verdicts
    }

    /// Record one unconditional SQL advisory without enabling per-call verdict collection.
    #[doc(hidden)]
    pub fn record_sql_advisory(&self, mut advisory: SqlObligationVerdict) {
        advisory.application = self.sql_application.clone();
        self.record_sql_advisory_with_application(advisory);
    }

    fn record_sql_advisory_with_application(&self, advisory: SqlObligationVerdict) {
        let mut advisory = advisory;
        advisory.advisory = true;
        self.sql_advisories
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap()
            .push(advisory);
    }

    /// Report-local result sink over the same prepared source and SQL facts.
    pub fn with_fresh_sql_verdicts(&self) -> Self {
        let mut view = self.view_with_supplemental(&Self::default(), self.graph_files.clone());
        view.sql_advisories = Arc::default();
        view.enable_sql_verdicts();
        view
    }

    pub fn enable_sql_verdicts(&mut self) {
        self.sql_verdicts = Some(Arc::default());
    }

    pub fn wants_sql_verdicts(&self) -> bool {
        self.sql_verdicts.is_some()
    }

    /// Borrow one prepared request through a configured rule application.
    /// The shared sink remains report-local; creating this view is opt-in.
    pub fn for_sql_application<'a>(
        &'a self,
        index: usize,
        name: Option<&'a str>,
    ) -> Option<SqlApplicationFacts<'a>> {
        self.sql_verdicts.as_ref()?;
        Some(self.for_sql_application_with_advice(index, name))
    }

    /// Borrow a configured application for regular verdicts or lazy advisories.
    #[doc(hidden)]
    pub fn for_sql_application_with_advice<'a>(
        &'a self,
        index: usize,
        name: Option<&'a str>,
    ) -> SqlApplicationFacts<'a> {
        SqlApplicationFacts {
            facts: self,
            sink: self.sql_verdicts.as_deref(),
            index,
            name,
            low_rule: None,
        }
    }
}
mod runtime;
pub use runtime::SqlFactContext;

impl SqlFactContext for CheckFactMap {
    fn prepared(&self) -> &CheckFactMap {
        self
    }
    fn record_sql_verdict(&self, verdict: SqlObligationVerdict) {
        self.record_sql_verdict(verdict);
    }
}

/// Identity borrows the configuration; no prepared containers or sinks are copied.
#[doc(hidden)]
pub struct SqlApplicationFacts<'a> {
    facts: &'a CheckFactMap,
    sink: Option<&'a Mutex<Vec<SqlObligationVerdict>>>,
    index: usize,
    name: Option<&'a str>,
    low_rule: Option<String>,
}

impl SqlFactContext for SqlApplicationFacts<'_> {
    fn low_sql_application(&self) -> Option<(&str, usize)> {
        self.low_rule.as_deref().map(|rule| (rule, self.index))
    }
    fn prepared(&self) -> &CheckFactMap {
        self.facts
    }
    fn record_sql_verdict(&self, mut verdict: SqlObligationVerdict) {
        let Some(sink) = self.sink else {
            return;
        };
        runtime::explain_low(&mut verdict, self.low_rule.is_some());
        verdict.application = Some(
            crate::codebase::postgres_analysis::verdict::SqlRuleApplication {
                index: self.index,
                name: self.name.map(str::to_string),
            },
        );
        sink.lock().unwrap().push(verdict);
    }
    fn record_sql_advisory(&self, mut advisory: SqlObligationVerdict) {
        runtime::explain_low(&mut advisory, self.low_rule.is_some());
        advisory.application = Some(
            crate::codebase::postgres_analysis::verdict::SqlRuleApplication {
                index: self.index,
                name: self.name.map(str::to_string),
            },
        );
        self.facts.record_sql_advisory_with_application(advisory);
    }
}
