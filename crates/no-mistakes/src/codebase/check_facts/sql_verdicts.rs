use super::CheckFactMap;
use crate::codebase::postgres::SqlObligationVerdict;
mod skipped_statements;
use std::sync::{Arc, Mutex};

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "sql_verdicts/tests.rs"]
mod tests;

impl CheckFactMap {
    /// SQL-looking member `.query` calls that were not proven to be executors.
    #[doc(hidden)]
    pub fn unproven_member_query_sql(&self) -> u32 {
        self.unproven_member_query_sql
    }

    pub fn unproven_member_query_sites(
        &self,
        root: &std::path::Path,
    ) -> Vec<crate::codebase::postgres_analysis::UnprovenMemberQuerySite> {
        if self.unproven_member_query_sql == 0 {
            return Vec::new();
        }
        (crate::codebase::postgres_analysis::hooks().unproven_sites)(root, &self.ts)
    }

    #[doc(hidden)]
    pub fn enable_baseline_sql_gaps(&mut self) {
        self.baseline_sql_gaps = Some(Arc::default());
    }

    pub fn record_sql_verdict(&self, mut verdict: SqlObligationVerdict) {
        if let Some(sink) = &self.sql_verdicts {
            verdict.application = self.sql_application.clone();
            sink.lock().unwrap().push(verdict);
        }
    }

    pub fn sql_verdicts(&self) -> Vec<SqlObligationVerdict> {
        let mut verdicts = self
            .sql_verdicts
            .as_ref()
            .map(|sink| sink.lock().unwrap().clone())
            .unwrap_or_default();
        if let Some(sink) = self.sql_advisories.get() {
            verdicts.extend(sink.lock().unwrap().iter().cloned());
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

    fn record_sql_advisory_with_application(&self, mut advisory: SqlObligationVerdict) {
        advisory.advisory = true;
        self.sql_advisories
            .get_or_init(|| Mutex::new(Vec::new()))
            .lock()
            .unwrap()
            .push(advisory);
    }

    /// Report-local result sink over the same prepared source and SQL facts.
    pub fn with_fresh_sql_verdicts(&self) -> Self {
        self.with_fresh_sql_evidence(true)
    }

    /// Blocking checks also record query gaps, even without a verdict request.
    #[doc(hidden)]
    pub fn with_fresh_sql_evidence(&self, collect_verdicts: bool) -> Self {
        let mut view = self.view_with_supplemental(&Self::default(), self.graph_files.clone());
        view.query_gaps = Arc::default();
        view.sql_advisories = Arc::default();
        view.sql_verdicts = collect_verdicts.then(Arc::default);
        view
    }

    pub fn enable_sql_verdicts(&mut self) {
        self.sql_verdicts = Some(Arc::default());
    }

    pub fn wants_sql_verdicts(&self) -> bool {
        self.sql_verdicts.is_some()
    }

    /// Borrow one prepared request through a configured rule application.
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
        self.application_facts(index, name, true)
    }

    /// Keep gap identity without stamping advisories unless verdicts are enabled.
    #[doc(hidden)]
    pub fn for_sql_application_gaps<'a>(
        &'a self,
        index: usize,
        name: Option<&'a str>,
    ) -> SqlApplicationFacts<'a> {
        self.application_facts(index, name, self.sql_verdicts.is_some())
    }

    fn application_facts<'a>(
        &'a self,
        index: usize,
        name: Option<&'a str>,
        stamp_advisories: bool,
    ) -> SqlApplicationFacts<'a> {
        SqlApplicationFacts {
            facts: self,
            sink: self.sql_verdicts.as_deref(),
            index,
            name,
            stamp_advisories,
            low_rule: None,
        }
    }
}
mod runtime;
pub use runtime::SqlFactContext;
pub(crate) use runtime::LOW_SQL_REWRITE;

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
    stamp_advisories: bool,
    low_rule: Option<String>,
}

impl SqlFactContext for SqlApplicationFacts<'_> {
    fn application_index(&self) -> Option<usize> {
        Some(self.index)
    }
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
        self.explain_low(&mut verdict);
        verdict.application = Some(
            crate::codebase::postgres_analysis::verdict::SqlRuleApplication {
                index: self.index,
                name: self.name.map(str::to_string),
            },
        );
        sink.lock().unwrap().push(verdict);
    }
    fn record_sql_advisory(&self, mut advisory: SqlObligationVerdict) {
        if !self.stamp_advisories {
            self.facts.record_sql_advisory(advisory);
            return;
        }
        self.explain_low(&mut advisory);
        advisory.application = Some(
            crate::codebase::postgres_analysis::verdict::SqlRuleApplication {
                index: self.index,
                name: self.name.map(str::to_string),
            },
        );
        self.facts.record_sql_advisory_with_application(advisory);
    }
}
