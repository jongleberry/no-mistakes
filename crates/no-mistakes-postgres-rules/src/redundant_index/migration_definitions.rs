mod events;
mod file_analysis;
mod index_effects;
mod search_path;
mod session;
mod table_parents;
mod temporaries;
mod transactions;

use super::{findings::finding, Options};
use no_mistakes_postgres_sql::{
    migration_order::cmp_sql_rel, types::SqlMigrationDefinition, SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::path::Path;

pub(super) fn scan(
    root: &Path,
    schema: &[&SqlSchemaFileFacts],
    opts: &Options,
) -> Vec<RuleFinding> {
    if !opts.detect_repeated_definitions {
        return Vec::new();
    }
    let mut files: Vec<_> = schema
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    files.sort_by(|left, right| cmp_sql_rel(&left.0, &right.0));
    let mut session = session::Session::default();
    let mut findings = Vec::new();
    for (rel, file) in &files {
        session.start_file(opts.migration_runner);
        let analysis = file_analysis::FileAnalysis::prepare(file, &mut session);
        for event in &file.definition_events {
            findings.extend(events::apply(&mut session, &analysis, rel, event));
        }
        file_analysis::FileAnalysis::finish(file, &mut session);
        session.finish_file(opts.migration_runner);
    }
    findings
}

fn repeated(
    rel: &str,
    line: usize,
    definition: &SqlMigrationDefinition,
    original: &str,
) -> RuleFinding {
    let name = definition
        .name
        .iter()
        .map(|part| format!("\"{}\"", part.replace('"', "\"\"")))
        .collect::<Vec<_>>()
        .join(".");
    let description = match &definition.argument_types {
        Some(args) => format!("function {name}({})", args.join(", ")),
        None => format!("index {name}"),
    };
    finding(
        rel,
        line,
        format!(
            "{description} was already created in {original}. Remove the repeated definition or document why the replacement is intentional."
        ),
        "repeated-migration-definition",
    )
}
