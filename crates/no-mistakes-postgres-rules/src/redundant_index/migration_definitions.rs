mod events;
mod file_analysis;
mod index_effects;
mod search_path;
mod session;
mod table_parents;
mod temporaries;
mod transactions;

use super::{
    findings::finding,
    redundancy::{table_identity, LiveIndex},
    Options,
};
use no_mistakes_postgres_sql::{
    idents::{relation_suffix_name, truncate_identifier},
    migration_order::sort_sql_files,
    schema_state::{SqlSchemaEventKind, SqlSchemaTableMutation},
    types::SqlMigrationDefinition,
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::{collections::BTreeSet, path::Path};

#[derive(Default)]
pub(super) struct Analysis {
    pub findings: Vec<RuleFinding>,
    indexes: BTreeSet<(String, usize, String)>,
    constraint_drops: BTreeSet<String>,
}

impl Analysis {
    pub(super) fn is_live(&self, candidate: &LiveIndex<'_>) -> bool {
        let index = candidate.index;
        if let Some(name) = &index.name {
            return self.indexes.contains(&(
                candidate.rel.clone(),
                index.line,
                truncate_identifier(relation_suffix_name(name)),
            ));
        }
        // Generated constraint names are absent from index facts. Avoid
        // relying on implicit coverage after a constraint drop on this table.
        index.unique
            && !self
                .constraint_drops
                .contains(&relation_suffix_name(table_identity(index)))
    }
}

pub(super) fn scan(root: &Path, schema: &[&SqlSchemaFileFacts], opts: &Options) -> Analysis {
    let mut files: Vec<_> = schema
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    sort_sql_files(&mut files, |(rel, _)| rel.clone());
    let mut session = session::Session::default();
    let mut findings = Vec::new();
    for (rel, file) in &files {
        session.start_file(opts.migration_runner);
        let analysis = file_analysis::FileAnalysis::prepare(file, &mut session);
        for event in &file.definition_events {
            let repeated = events::apply(&mut session, &analysis, rel, event);
            if opts.detect_repeated_definitions {
                findings.extend(repeated);
            }
        }
        file_analysis::FileAnalysis::finish(file, &mut session);
        session.finish_file(opts.migration_runner);
    }
    let indexes = session
        .live
        .iter()
        .filter_map(|(definition, entry)| {
            if definition.argument_types.is_some() {
                return None;
            }
            Some((
                entry.file.to_owned(),
                entry.line,
                definition.name.last()?.clone(),
            ))
        })
        .collect();
    let constraint_drops = schema
        .iter()
        .flat_map(|file| &file.schema_events)
        .filter_map(|event| match &event.kind {
            SqlSchemaEventKind::AlterTable {
                table,
                mutation: SqlSchemaTableMutation::DropConstraint { .. },
                ..
            } => Some(table.name.clone()),
            _ => None,
        })
        .collect();
    Analysis {
        findings,
        indexes,
        constraint_drops,
    }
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
