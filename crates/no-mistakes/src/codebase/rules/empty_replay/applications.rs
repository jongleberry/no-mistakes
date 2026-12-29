//! The empty-replay finding for one application of a catalog-reading rule.
use super::{creates_lasting_table, finding, turned_off};
use crate::codebase::check_facts::{CheckFactMap, PathMembership, SqlApplicationFacts};
use crate::codebase::postgres::{PostgresSchemaOptions, SchemaCatalog};
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::rules::RuleFinding;
use crate::codebase::rules::{
    postgres_no_transformed_uuid_predicates as uuid, postgres_required_predicates as required,
};
use crate::codebase::ts_source::SourceStore;
use crate::config::v2::{schema::RuleDef, NoMistakesConfig};
use anyhow::Result;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy)]
pub struct Application<'a> {
    pub root: &'a Path,
    pub config: &'a NoMistakesConfig,
    pub rule: &'a RuleDef,
    pub files: &'a [PathBuf],
    pub sources: &'a SourceStore,
    pub facts: &'a CheckFactMap,
    /// The replayed catalog, or an empty one when no migration file matched.
    pub catalog: &'a SchemaCatalog,
}

/// What a rule would read: its selected SQL files, and whether table facts would matter.
pub struct Probe {
    pub sql_paths: Vec<PathBuf>,
    pub judged: bool,
}

impl<'a> Application<'a> {
    /// The facts view the rule's own scan reads for this application.
    pub fn view(&self, index: usize) -> Result<SqlApplicationFacts<'a>> {
        let view = self
            .facts
            .for_sql_application_with_advice(index, self.rule.name.as_deref());
        let low = self.config.effective_rule_analysis(self.rule)?.effort
            == crate::config::v2::Effort::Low;
        Ok(
            if low
                && crate::codebase::postgres::sql_identifier_syntax::statement_policy::supports(
                    &self.rule.rule,
                )
            {
                view.with_low_sql(&self.rule.rule)
            } else {
                view
            },
        )
    }

    /// The files the rule selects before its own include and exclude options.
    pub fn rule_files(&self) -> Result<Vec<PathBuf>> {
        crate::codebase::rules::selected_rule_files(self.root, self.config, self.rule, self.files)
    }

    /// The application and SQL files of a rule narrowed by `include` and `exclude` globs.
    pub fn globbed_files(
        &self,
        include: &[String],
        exclude: &[String],
        schema: &PostgresSchemaOptions,
    ) -> Result<(Vec<PathBuf>, Vec<PathBuf>)> {
        let files = no_mistakes_postgres_rules::sql_glob_rules::filter_files(
            self.root,
            &self.rule.rule,
            self.rule_files()?,
            include,
            exclude,
        )?;
        let sql_paths = crate::codebase::postgres::postgres_sql_paths(self.root, &files, schema)?;
        Ok((files, sql_paths))
    }
}

pub fn application_finding(
    application: &Application<'_>,
    migrations: &[String],
) -> Result<Option<RuleFinding>> {
    type Run = fn(&Application<'_>, usize) -> Result<Probe>;
    let (run, unchecked): (Run, &str) = match application.rule.rule.as_str() {
        uuid::RULE_ID => (uuid::replay_probe, "UUID column types were not checked"),
        required::RULE_ID => (required::replay_probe, "partition keys were not checked"),
        _ => return Ok(None),
    };
    run_probe_finding(application, migrations, run, unchecked)
}

pub fn run_probe_finding(
    application: &Application<'_>,
    migrations: &[String],
    run: fn(&Application<'_>, usize) -> Result<Probe>,
    unchecked: &str,
) -> Result<Option<RuleFinding>> {
    let Application {
        root,
        config,
        rule,
        files,
        sources,
        facts,
        catalog,
    } = *application;
    let index = config
        .rule_applications(&rule.rule)
        .iter()
        .position(|candidate| std::ptr::eq(*candidate, rule))
        .unwrap_or_default();
    let probe = run(application, index)?;
    // Selected files that are themselves migrations were already replayed.
    let replayed = crate::codebase::postgres::postgres_sql_paths(
        root,
        files,
        &PostgresSchemaOptions {
            sql_include: migrations.to_vec(),
        },
    )?;
    let replayed = PathMembership::new(&replayed);
    let mut declares = false;
    for path in probe
        .sql_paths
        .iter()
        .filter(|path| !replayed.contains(path))
    {
        declares |= creates_lasting_table(facts, path)?;
    }
    if !turned_off(true, Some(catalog), declares, || Ok(probe.judged))? {
        return Ok(None);
    }
    let anchor = ConfigAnchor::resolve(root, config, Some(sources), rule);
    let mut item = finding(&anchor, &rule.rule, unchecked, "the queried tables", None);
    if crate::codebase::rules::entry_messages::applies_entry_message_itself(&rule.rule) {
        item.message = rule.with_message(item.message);
    }
    Ok(Some(item))
}
