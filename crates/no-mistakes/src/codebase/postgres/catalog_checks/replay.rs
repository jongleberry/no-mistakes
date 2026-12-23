use super::CatalogCheckInputs;
use crate::codebase::rules::empty_replay::{application_finding, Application};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;
use no_mistakes_postgres_engine::catalog::supplement::static_projection;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
use no_mistakes_rule_kernel::finding::RuleFinding;

/// What a rule says when the migrations it asked for declare no table.
pub(super) fn finding(
    input: &CatalogCheckInputs<'_>,
    rule: &RuleDef,
    replayed: Option<&SchemaCatalog>,
    schema: Option<&str>,
    migrations: &[String],
) -> Result<Option<RuleFinding>> {
    if replayed.is_some_and(|catalog| catalog.tables().next().is_some()) {
        return Ok(None);
    }
    let empty;
    let catalog = match replayed {
        Some(catalog) => catalog,
        None => {
            empty = static_projection(&SchemaState::from_named_files(&[]), schema)?;
            &empty
        }
    };
    application_finding(
        &Application {
            root: input.root,
            config: input.config,
            rule,
            files: input.files,
            sources: input.sources,
            facts: input.facts,
            catalog,
        },
        migrations,
    )
}
