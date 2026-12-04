use super::{CompiledOptions, PostgresFindings, SourceStore, SqlFactContext};
use crate::codebase::postgres::{EmbeddedSqlFileFacts, SchemaCatalog};
use crate::codebase::ts_source::relative_slash_path;
use no_mistakes_postgres_rules::explicit_columns::evaluate_fragments;
use std::path::Path;

pub(super) fn scan(
    root: &Path,
    opts: &CompiledOptions,
    embedded: &[&EmbeddedSqlFileFacts],
    catalog: &SchemaCatalog,
    sources: &SourceStore,
    prepared: &dyn SqlFactContext,
    findings: &mut PostgresFindings,
) {
    for file in embedded {
        if file.call_fragments.is_empty() && file.param_append_fragments.is_empty() {
            continue;
        }
        let rel = relative_slash_path(root, &file.path);
        let source =
            no_mistakes_rule_kernel::source_access::read_language_source(sources, &file.path);
        let evaluation = evaluate_fragments(file, &rel, source.as_deref(), &opts.policy, catalog);
        findings.extend(evaluation.findings);
        for advisory in evaluation.advisories {
            prepared.record_sql_advisory(advisory);
        }
    }
}
