use super::ext::CheckFileFactsPostgresExt;
use super::file::PostgresFileFacts;
use crate::postgres::EmbeddedSqlFileFacts;
use no_mistakes_core::codebase::check_facts::{CheckFileFacts, SqlSourcePrerequisites};

impl CheckFileFactsPostgresExt for CheckFileFacts {
    fn embedded_mut(&mut self, index: usize) -> &mut EmbeddedSqlFileFacts {
        super::file::file_embedded_mut(self, index)
    }
    fn postgres_if_present(&self) -> Option<&PostgresFileFacts> {
        super::file::file_postgres_if_present(self)
    }
    fn postgres(&self) -> &PostgresFileFacts {
        super::file::file_postgres(self)
    }
    fn postgres_for_policy(&self) -> &PostgresFileFacts {
        super::file::file_postgres_for_policy(self)
    }
    fn postgres_and_source_prerequisites(
        &mut self,
    ) -> (&PostgresFileFacts, &mut SqlSourcePrerequisites) {
        super::file::file_postgres_and_source_prerequisites(self)
    }
    fn postgres_if_present_mut(&mut self) -> Option<&mut PostgresFileFacts> {
        super::file::file_postgres_if_present_mut(self)
    }
    fn postgres_mut(&mut self) -> &mut PostgresFileFacts {
        super::file::file_postgres_mut(self)
    }
}
