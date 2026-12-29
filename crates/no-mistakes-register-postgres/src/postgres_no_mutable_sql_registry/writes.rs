use super::super::postgres_sql_cross_file::{
    registry_route, unique_export, unique_namespace_member, RegistryRoutes, UniqueExport,
};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::ImportedBindingKind;
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use no_mistakes_postgres_engine::no_mutable_sql_registry::WriteIndex;
use no_mistakes_postgres_rules::no_mutable_sql_registry::MutatedExport;
use std::path::Path;

pub(super) fn mutated_exports(
    graph: &DepGraph,
    facts: &CheckFactMap,
    routes: &RegistryRoutes<'_>,
) -> Vec<MutatedExport> {
    let mut out = Vec::new();
    for writer in facts.graph_file_universe() {
        let Some(ts) = facts.get_ts_facts(writer) else {
            continue;
        };
        let Some(index) = writer_index(ts) else {
            continue;
        };
        for binding in &ts.imported_bindings {
            if binding.is_type_only {
                continue;
            }
            for member in index.namespace_writes(&binding.local) {
                push_write(
                    &mut out,
                    registry_route(graph, routes, writer, &binding.local, &[member]),
                    writer,
                );
            }
            if binding.kind == ImportedBindingKind::Namespace {
                for member in index.namespace_writes(&binding.local) {
                    push_write(
                        &mut out,
                        unique_namespace_member(graph, facts, writer, &binding.local, &member),
                        writer,
                    );
                }
                continue;
            }
            if !index.member_write(&binding.local) {
                continue;
            }
            push_write(
                &mut out,
                unique_export(graph, facts, routes, writer, &binding.local),
                writer,
            );
        }
        for binding in ts
            .value_flow
            .bindings
            .iter()
            .filter(|binding| binding.owner.is_none())
        {
            if index.member_write(&binding.name) {
                push_write(
                    &mut out,
                    registry_route(graph, routes, writer, &binding.name, &[]),
                    writer,
                );
            }
            for member in index.namespace_writes(&binding.name) {
                push_write(
                    &mut out,
                    registry_route(graph, routes, writer, &binding.name, &[member]),
                    writer,
                );
            }
        }
    }
    out.sort();
    out.dedup();
    out
}

fn push_write(out: &mut Vec<MutatedExport>, unique: Option<UniqueExport>, writer: &Path) {
    let Some(unique) = unique else {
        return;
    };
    if unique.producer == *writer {
        return;
    }
    out.push(MutatedExport {
        producer: unique.producer,
        exported: unique.exported,
        writer: writer.to_path_buf(),
    });
}

pub(super) fn writer_index(ts: &TsFileFacts) -> Option<WriteIndex> {
    if ts.parse_error.is_some() || ts.operational_error.is_some() {
        return None;
    }
    if !ts
        .imported_bindings
        .iter()
        .any(|binding| !binding.is_type_only)
        && !ts
            .value_flow
            .bindings
            .iter()
            .any(|binding| binding.owner.is_none())
    {
        return None;
    }
    Some(WriteIndex::new(&ts.value_flow))
}
