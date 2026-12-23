use super::EvaluatePolicy;
use super::{catalog_predicates::Checks, statement_shapes, CompiledOptions, RULE_ID};
use crate::codebase::check_facts::SqlFactContext;
use crate::codebase::dependencies::extract::is_indexable;
use crate::codebase::postgres::{postgres_sql_paths, prepared::rust_sql, statements::SqlFactSite};
use crate::codebase::ts_source::relative_slash_path;
use anyhow::Context;
use no_mistakes_rule_kernel::source_access::read_language_source;
use std::path::{Path, PathBuf};
mod call_fallback;
mod fragments;
use no_mistakes_postgres_rules::sql_shape_policy::unknown;
mod verdicts;
pub(super) use no_mistakes_postgres_rules::sql_shape_policy::finding;
pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    files: &[PathBuf],
    sources: &crate::codebase::ts_source::SourceStore,
    facts: &dyn SqlFactContext,
) -> anyhow::Result<crate::codebase::rules::PostgresFindings> {
    let catalog_checks = Checks::new(opts, facts, root, sources)?;
    let schema = catalog_checks.as_ref().map(Checks::catalog);
    let prepared = facts.prepared();
    let mut findings = crate::codebase::rules::PostgresFindings::default();
    let mut dedup = crate::codebase::rules::VariantFindingDedup::for_root(root, sources);
    let mut fragment_findings = fragments::Findings::default();
    let mut fallback_findings = Vec::new();
    let paths = files.iter().filter(|path| {
        is_indexable(path) || (!facts.is_low_sql() && rust_sql::supports(path, &opts.embedded))
    });
    for path in paths.clone() {
        let file = prepared
            .embedded_sql(path, &opts.embedded)
            .context(format!("{RULE_ID} failed to collect PostgreSQL facts"))?;
        super::audit::observe_embedded(opts, file, prepared);
        if facts.wants_sql_verdicts() {
            verdicts::record(root, opts, file, facts, schema)?;
        }
        let rel = relative_slash_path(root, &file.path);
        unknown::record(&rel, |finding| findings.push(finding), file, opts);
        let text = read_language_source(sources, path);
        let source = text.as_deref();
        super::lookup::record(opts, prepared, file, &rel, &mut findings)?;
        super::audit::observe_source(opts, source);
        if opts.shapes.union_arm_per_item {
            super::union_per_item::record(&rel, file, opts, facts, source, &mut findings);
        }
        let fragments = prepared.postgres_fragments(path, &opts.embedded)?;
        fallback_findings.extend(
            fragments
                .iter()
                .filter(|fragment| fragment.is_call_fallback())
                .flat_map(|fragment| call_fallback::findings(&rel, fragment, opts, source)),
        );
        for fragment in fragments
            .iter()
            .filter(|fragment| !fragment.is_call_fallback())
        {
            let statements = &fragment.statements;
            super::audit::observe_statements(opts, statements);
            let line_at =
                |line: usize| fragment.line.saturating_add(line as u32).saturating_sub(1) as usize;
            for (index, finding) in super::functions::located_findings(
                &rel,
                statements,
                &opts.shapes,
                &opts.banned_functions,
                line_at,
            ) {
                fragment_findings.push(fragment, SqlFactSite::Function(index), source, finding);
            }
            if opts.fail_standalone_unanalyzable && unknown::failed(file, fragment) {
                fragment_findings.push(
                    fragment,
                    SqlFactSite::Origin,
                    source,
                    finding(
                        &rel,
                        fragment.line.max(1) as usize,
                        "builder SQL is not statically recoverable for shape policy",
                        opts.shapes.unanalyzable_target(),
                    ),
                );
                continue;
            }
            for (select_index, select) in statements.selects.iter().enumerate() {
                for (site, finding) in super::select_findings::located_findings(
                    &rel,
                    select,
                    &opts.shapes,
                    select_index,
                    line_at,
                ) {
                    fragment_findings.push(fragment, site, source, finding);
                }
            }
            let catalog = catalog_checks
                .iter()
                .flat_map(|checks| checks.check(&rel, source, statements, Some(fragment)));
            let shapes = statement_shapes::located_findings(
                &rel,
                statements,
                &opts.evaluator(),
                schema,
                line_at,
            );
            for (site, finding) in shapes.into_iter().chain(catalog) {
                fragment_findings.push(fragment, site, source, finding);
            }
        }
    }
    let sql_paths = postgres_sql_paths(root, files, &opts.schema)?;
    let native = sql_paths.iter().map(|path| (path, None));
    let projections = native.chain(paths.map(|path| (path, Some(&opts.embedded))));
    for (path, profile) in projections {
        for file in prepared.postgres_statements(path, profile)? {
            super::audit::observe_statements(opts, file);
            let rel = relative_slash_path(root, &file.path);
            let source = read_language_source(sources, path);
            super::audit::observe_source(opts, source.as_deref());
            for (index, finding) in super::functions::located_findings(
                &rel,
                file,
                &opts.shapes,
                &opts.banned_functions,
                |line| line.max(1),
            ) {
                fragment_findings.push_complete(
                    &mut findings,
                    file,
                    SqlFactSite::Function(index),
                    source.as_deref(),
                    finding,
                    &mut dedup,
                );
            }
            if opts.advise_unanalyzable && profile.is_none() {
                crate::codebase::rules::native_sql_advice::record_parse_failures(
                    facts,
                    RULE_ID,
                    &opts.embedded,
                    &rel,
                    source.as_deref().unwrap_or_default(),
                    file,
                );
            }
            fragment_findings.push_parse_failures(
                &rel,
                &mut findings,
                file,
                source.as_deref(),
                opts,
                &mut dedup,
            );
            for (select_index, select) in file.selects.iter().enumerate() {
                for (site, finding) in super::select_findings::located_findings(
                    &rel,
                    select,
                    &opts.shapes,
                    select_index,
                    |line| line.max(1),
                ) {
                    fragment_findings.push_complete(
                        &mut findings,
                        file,
                        site,
                        source.as_deref(),
                        finding,
                        &mut dedup,
                    );
                }
            }
            let catalog = catalog_checks
                .iter()
                .flat_map(|checks| checks.check(&rel, source.as_deref(), file, None));
            for (site, finding) in
                statement_shapes::located_findings(&rel, file, &opts.evaluator(), schema, |line| {
                    line.max(1)
                })
                .into_iter()
                .chain(catalog)
            {
                fragment_findings.push_complete(
                    &mut findings,
                    file,
                    site,
                    source.as_deref(),
                    finding,
                    &mut dedup,
                );
            }
        }
    }
    fragment_findings.extend(&mut findings);
    findings.extend(fallback_findings);
    findings.sort();
    Ok(findings)
}
