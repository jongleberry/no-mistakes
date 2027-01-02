use super::{Mode, CHECKS};
pub use file::evaluate;

pub type DocumentedRowLocks = BTreeSet<(usize, usize)>;
use no_mistakes_postgres_engine::{EmbeddedSqlCall, SchemaCatalog};
use std::collections::{BTreeMap, BTreeSet};
pub use triggers::Triggers;

pub struct ScanContext<'a> {
    pub triggers: &'a Triggers<'a>,
    pub catalog: Option<&'a SchemaCatalog>,
    pub documented: &'a DocumentedRowLocks,
}
mod ddl;
mod file;

mod rows;
mod sequences;
mod settings;
mod statement_checks;
mod statements;
mod triggers;
mod writes;

fn has_schema_proofs(catalog: &SchemaCatalog) -> bool {
    catalog.from_migrations()
        || catalog.coverage() == no_mistakes_postgres_engine::CatalogCoverage::Complete
}

pub struct Site<'a> {
    pub file: &'a str,
    pub source: &'a str,
    pub call: &'a EmbeddedSqlCall,
}
pub trait Output {
    fn write_set(&mut self, site: &Site<'_>, relation: &str) -> bool;
    fn unresolved(&mut self, site: &Site<'_>, message: &str);
    fn unresolved_sql_recovery(
        &mut self,
        site: &Site<'_>,
        span: (u32, u32),
        covered_by_ratchet: bool,
    );
    fn mode(&self, check: &str) -> Mode;
    fn emit(
        &mut self,
        site: &Site<'_>,
        check: &str,
        relation: Option<&str>,
        key: Option<&str>,
        message: &str,
    );
}
