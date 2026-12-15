use super::CheckFactMap;
use std::collections::BTreeMap;

impl CheckFactMap {
    /// Count executor recovery failures before adding independent advisories.
    #[doc(hidden)]
    pub fn sql_skipped_statements(&self) -> BTreeMap<String, usize> {
        let Some(sink) = &self.sql_verdicts else {
            return BTreeMap::new();
        };
        let verdicts = sink.lock().unwrap();
        no_mistakes_postgres_engine::check_analysis::skipped_statements(&verdicts)
    }
}
