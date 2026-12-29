use super::super::super::{MigrationRunner, RunnerSession, RunnerTransaction};
use no_mistakes_postgres_sql::{
    schema_state::{SchemaCoverageCategory, SchemaIndex, SchemaState},
    SqlSchemaFileFacts,
};
use no_mistakes_rule_kernel::paths::relative_slash_path;
use std::{collections::BTreeMap, path::Path};

pub(in super::super) struct Projection {
    pub(super) gaps: BTreeMap<(String, usize), usize>,
    pub(super) order: BTreeMap<String, usize>,
    pub(super) by_file: BTreeMap<String, BTreeMap<usize, Vec<Survivor>>>,
}

pub(super) struct Survivor {
    pub(super) schema: String,
    pub(super) table: String,
    pub(super) index: SchemaIndex,
}

pub(in super::super) fn project(
    root: &Path,
    facts: &[&SqlSchemaFileFacts],
    runner: MigrationRunner,
) -> Projection {
    let files: Vec<_> = facts
        .iter()
        .map(|file| (relative_slash_path(root, &file.path), *file))
        .collect();
    let refs: Vec<_> = files
        .iter()
        .map(|(file, facts)| (file.as_str(), *facts))
        .collect();
    let state = SchemaState::for_index_comparison(
        &refs,
        runner.session == RunnerSession::Shared,
        runner.transaction == RunnerTransaction::PerFile,
    );
    let mut gaps: BTreeMap<_, _> = state
        .opaque_statements
        .into_iter()
        .filter(|gap| gap.categories.contains(&SchemaCoverageCategory::Indexes))
        .map(|gap| ((gap.file, gap.line), gap.line))
        .collect();
    // Failed SQL chunks count in schema ordinals but can be absent from
    // the parsed index list. Never bind a later index to a shifted ordinal.
    for (file, facts) in &files {
        if let Some(first) = facts
            .unanalyzable_statements
            .iter()
            .map(|gap| gap.line)
            .min()
        {
            gaps.extend(
                facts
                    .indexes
                    .iter()
                    .filter(|i| i.line >= first)
                    .map(|i| ((file.clone(), i.line), first)),
            );
        }
    }
    let mut projection = Projection {
        order: state
            .migration_order
            .into_iter()
            .enumerate()
            .map(|(i, file)| (file, i))
            .collect(),
        gaps,
        by_file: BTreeMap::new(),
    };
    for ((schema, table), relation) in state.relations {
        for index in relation.indexes.into_values() {
            if let Some(order) = index.provenance.index_origin {
                projection
                    .by_file
                    .entry(index.provenance.file.clone())
                    .or_default()
                    .entry(order)
                    .or_default()
                    .push(Survivor {
                        schema: schema.clone(),
                        table: table.clone(),
                        index,
                    });
            }
        }
    }
    projection
}
