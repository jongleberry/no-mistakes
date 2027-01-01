use super::{CatalogCheckInputs, Reports, Scope};
use anyhow::Result;
use no_mistakes_core::codebase::rules::rule_set::PostgresEmptyReplayRequest;
use no_mistakes_core::config::v2::schema::RuleDef;
use no_mistakes_postgres_engine::catalog::supplement::static_projection;
use no_mistakes_postgres_engine::{SchemaCatalog, SchemaState};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::BTreeSet;

/// The migration patterns, when replay is the only source of table facts.
pub(super) fn migrations(live: bool, scope: &Scope) -> Option<Vec<String>> {
    (!live && scope.path.is_empty() && !scope.migrations.is_empty())
        .then(|| scope.migrations.clone())
}

pub(super) struct Request<'a> {
    pub(super) input: &'a CatalogCheckInputs<'a>,
    pub(super) rule: &'a RuleDef,
    pub(super) schema: Option<&'a str>,
    pub(super) migrations: Option<Vec<String>>,
    pub(super) replayed: Option<&'a SchemaCatalog>,
    /// The warnings before binding, when no catalog was bound.
    pub(super) before_skip: Option<BTreeSet<String>>,
}

/// What a rule says when the migrations it asked for declare no table.
pub(super) fn report(
    request: Request<'_>,
    reports: &mut Reports,
    unresolved: &mut BTreeSet<RuleFinding>,
) -> Result<()> {
    let Request {
        input,
        rule,
        schema,
        migrations,
        replayed,
        before_skip,
    } = request;
    let Some(migrations) = migrations else {
        return Ok(());
    };
    if replayed.is_some_and(|catalog| catalog.tables().next().is_some()) {
        return Ok(());
    }
    let empty;
    let catalog = match replayed {
        Some(catalog) => catalog,
        None => {
            empty = static_projection(&SchemaState::from_named_files(&[]), schema)?;
            &empty
        }
    };
    let found = (crate::RULES.empty_replay_finding)(
        &PostgresEmptyReplayRequest {
            root: input.root,
            config: input.config,
            rule,
            files: input.files,
            sources: input.sources,
            facts: input.facts,
            catalog,
        },
        &migrations,
    )?;
    if let Some(finding) = found {
        // With no catalog bound, the finding replaces every warning binding added: that the
        // rule was skipped, or which parts were skipped while it still ran.
        if let Some(warnings) = before_skip {
            reports.warnings = warnings;
        }
        unresolved.insert(finding);
    }
    Ok(())
}
