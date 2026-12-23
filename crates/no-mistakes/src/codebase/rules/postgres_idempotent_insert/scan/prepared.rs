use super::{collect_findings, is_embedded_source, CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::rules::config_diagnostic::ConfigAnchor;
use crate::codebase::postgres::{
    postgres_sql_paths, record_sql_policy_verdicts, SqlStatementFileFacts,
};
use crate::codebase::ts_source::{relative_slash_path, SourceStore};
use no_mistakes_postgres_rules::idempotent_insert::{
    combined_triggers, judge_subcheck, Evaluation,
};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::path::{Path, PathBuf};

pub(crate) fn scan(
    root: &Path,
    allow_rust: bool,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &SourceStore,
    facts: &dyn SqlFactContext,
    // Set when the configuration asks for a migration replay.
    replay: Option<&ConfigAnchor>,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let prepared = facts.prepared();
    let schema_catalog = match opts.schema_catalog_path.as_deref() {
        None => None,
        Some(path) if opts.schema_catalog_inherited => prepared
            .postgres_ordering_catalog(path)
            .ok()
            .filter(|catalog| {
                catalog.coverage() == crate::codebase::postgres::CatalogCoverage::Complete
                    || catalog.from_migrations()
            }),
        Some(path) => Some(prepared.postgres_schema_catalog(path)?),
    };
    // A replay that declares no table has no facts to add to.
    let empty_replay = schema_catalog
        .is_some_and(|catalog| catalog.from_migrations() && catalog.tables().next().is_none());
    // No bound catalog means the migration patterns matched no file.
    let replay = replay.filter(|_| empty_replay || opts.schema_catalog_path.is_none());
    let schema_catalog = schema_catalog.filter(|_| !empty_replay);
    let sql_paths = postgres_sql_paths(root, files, &opts.schema)?;
    let schema = sql_paths
        .iter()
        .map(|path| prepared.postgres_readable_schema(path))
        .collect::<anyhow::Result<Vec<_>>>()?
        .into_iter()
        .flatten()
        .cloned()
        .collect::<Vec<_>>();
    let mut embedded = Vec::new();
    let mut statements: Vec<&SqlStatementFileFacts> = Vec::new();
    for path in &sql_paths {
        if let Some(file) = prepared.postgres_readable_statements(path, None)? {
            statements.extend(file);
        }
    }
    for path in files.iter().filter(|path| {
        is_embedded_source(path)
            || (allow_rust
                && opts.policy.scans_embedded()
                && crate::codebase::postgres::prepared::rust_sql::supports(path, &opts.embedded))
    }) {
        let file = prepared.embedded_sql(path, &opts.embedded)?;
        embedded.push(file);
        if let Some(projected) =
            prepared.postgres_readable_statements(path, Some(&opts.embedded))?
        {
            statements.extend(projected);
        }
    }
    // Legacy collection sorted SQL files and embedded calls by file before
    // deduplication; retain that order for unchanged finding attribution.
    statements.sort_by(|left, right| left.path.cmp(&right.path));
    let triggers = combined_triggers(&opts.policy, schema_catalog, statements.iter().copied());
    let evaluation = Evaluation::with_schema_catalog(
        &opts.policy,
        &schema,
        schema_catalog,
        &triggers,
        opts.fail_unanalyzable,
    )
    .with_declared_schema(opts.declared_schema.as_deref());
    if opts.policy.scans_embedded() && facts.wants_sql_verdicts() {
        let final_triggers = evaluation.final_triggers();
        let verdict_catalog = evaluation.verdict_catalog(&final_triggers);
        let checks = opts.policy.checks();
        for file in &embedded {
            record_sql_policy_verdicts(
                crate::codebase::postgres::SqlPolicyVerdictContext {
                    facts,
                    embedded: file,
                    statements: prepared.postgres_statements(&file.path, Some(&opts.embedded))?,
                },
                RULE_ID,
                &relative_slash_path(root, &file.path),
                &opts.embedded,
                &checks,
                opts.advise_unanalyzable,
                |check, _, statement| judge_subcheck(check, statement, &verdict_catalog),
            );
        }
    }
    let unchecked = replay.filter(|_| {
        statements.iter().any(|file| {
            (opts.policy.scans_embedded() || !is_embedded_source(&file.path))
                && opts.policy.leaves_generated_unchecked(file, &schema)
        })
    });
    let mut findings = collect_findings(root, opts, embedded, statements, sources, &evaluation);
    if let Some(anchor) = unchecked {
        findings.push(unchecked_replay(anchor));
        findings.sort();
    }
    Ok(findings)
}

/// One finding for the whole rule: every upsert target is equally unknown.
fn unchecked_replay(anchor: &ConfigAnchor) -> RuleFinding {
    let line = anchor.option_line("checkGenerated");
    let message = format!(
        "{}:{line}: generated arbiters were not checked: replaying the migrations selected by \
         postgresCatalog.sqlInclude (or the project's postgres.sqlInclude) proves no table, and \
         no selected file creates one. Point sqlInclude at the migrations that create the upsert \
         target tables, set postgresCatalog.schema to the schema that holds them, or set \
         schemaCatalogPath to a saved catalog.",
        anchor.file()
    );
    anchor.emit(RULE_ID, line, message, None, Some("insert".to_string()))
}
