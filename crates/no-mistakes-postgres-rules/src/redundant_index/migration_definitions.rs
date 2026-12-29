mod events;
mod file_analysis;
mod index_effects;
mod origins;
mod search_path;
mod session;
mod table_parents;
mod temporaries;
mod transactions;

use super::{findings::finding, redundancy::LiveIndex, Options};
use no_mistakes_postgres_sql::{
    migration_order::sort_sql_files, types::SqlMigrationDefinition, SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::{finding::RuleFinding, paths::relative_slash_path};
use std::{collections::BTreeMap, path::Path, rc::Rc};

pub(super) type Site = Rc<no_mistakes_postgres_sql::SchemaProvenance>;

#[derive(Clone)]
pub(super) enum Origin {
    Proven,
    Uncertain(Option<Site>),
}

#[derive(Default)]
pub(super) struct Analysis {
    pub findings: Vec<RuleFinding>,
    indexes: BTreeMap<(String, usize), Origin>,
}

impl Analysis {
    pub(super) fn origin(&self, candidate: &LiveIndex<'_>) -> Option<&Origin> {
        self.indexes
            .get(&(candidate.rel.clone(), candidate.index.source_order))
    }
}

pub(super) fn scan(
    root: &Path,
    schema: &[&SqlSchemaFileFacts],
    opts: &Options,
    projected: bool,
) -> Analysis {
    let mut files: Vec<_> = schema
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    sort_sql_files(&mut files, |(rel, _)| rel.clone());
    let mut session = session::Session::default();
    let mut findings = Vec::new();
    for (rel, file) in &files {
        session.start_file(opts.migration_runner);
        let analysis = file_analysis::FileAnalysis::prepare(file, &mut session, projected);
        for event in &file.definition_events {
            let repeated = events::apply(&mut session, &analysis, rel, event);
            if !projected {
                findings.extend(repeated);
            }
        }
        file_analysis::FileAnalysis::finish(rel, file, &mut session);
        session.finish_file(opts.migration_runner);
    }
    if projected {
        session.disconnect();
    }
    let indexes = session
        .origins
        .iter()
        .map(|((file, order), proven)| (((*file).to_owned(), *order), proven.clone()))
        .collect();
    Analysis { findings, indexes }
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
