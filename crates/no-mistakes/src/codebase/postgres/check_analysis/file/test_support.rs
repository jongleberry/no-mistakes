use crate::codebase::check_facts::CheckFileFacts;

impl CheckFileFacts {
    #[doc(hidden)]
    pub fn importer_evidence_summary(&self) -> (bool, bool) {
        let postgres = self.postgres();
        (
            postgres.importer_evidence.is_some(),
            postgres.embedded_sql.is_empty(),
        )
    }
}
