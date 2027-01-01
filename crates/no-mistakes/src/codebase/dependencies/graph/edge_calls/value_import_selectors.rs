fn project_value_import_selectors(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    imports: &mut ImportTargetMap,
    export_names: &FxHashMap<std::path::PathBuf, ExportNameEdges>,
) -> Vec<Edge> {
    let indexes = indexes.for_value_imports();
    let mut edges = project_export_reads(inputs, facts, resolver, &indexes, imports);
    project_namespace_value_exports(inputs, facts, resolver, &indexes, export_names, &mut edges);
    edges
}

fn project_standalone_export_reads(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: Option<&dyn TsFactLookup>,
    resolver: &dyn ImportResolution,
    imports: &mut ImportTargetMap,
) {
    // A full call graph already projects these reads with its shared indexes.
    if inputs.plan.value_import_selectors && !inputs.plan.calls {
        let facts = facts.expect("export reads require TS facts");
        project_export_reads(
            inputs,
            facts,
            resolver,
            &CallableResolutionIndexes::default().for_value_imports(),
            imports,
        );
    }
}

#[derive(Default)]
struct ExportReads {
    files: Vec<Option<PathBuf>>,
    ambiguous: Vec<PathBuf>,
}

fn project_export_reads(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    imports: &mut ImportTargetMap,
) -> Vec<Edge> {
    use rayon::prelude::*;
    // Other call-graph consumers require selectors for every importer.
    let scope = inputs
        .config_options
        .and_then(|config| config.export_readers.as_ref());
    let source_files = inputs.graph_files.import_sources(Some(facts));
    let files: Vec<_> = source_files
        .par_iter()
        .filter(|path| inputs.plan.calls || scope.is_none_or(|paths| paths.contains(*path)))
        .map(|path| {
            let mut used = ExportReads::default();
            let edges = value_imports_in_file(inputs, facts, resolver, indexes, path, &mut used);
            (path, edges, used)
        })
        .collect();
    let mut edges = Vec::new();
    for (path, file_edges, used) in files {
        edges.extend(file_edges);
        if !used.files.is_empty() || !used.ambiguous.is_empty() {
            let targets = imports
                .entry(inputs.interner.intern_path(path))
                .or_default();
            targets.used_exports = used
                .files
                .into_iter()
                .map(|file| file.map(|file| inputs.interner.intern_path(file)))
                .collect();
            if !used.ambiguous.is_empty() {
                targets.extras_mut().ambiguous_exports = used.ambiguous.into_boxed_slice();
            }
        }
    }
    edges
}

fn value_imports_in_file(
    inputs: &GraphEdgeBuildInputs<'_>,
    facts: &dyn TsFactLookup,
    resolver: &dyn ImportResolution,
    indexes: &CallableResolutionIndexes,
    path: &std::path::Path,
    used: &mut ExportReads,
) -> Vec<Edge> {
    use crate::codebase::dependencies::extract::{ImportedBinding, ImportedBindingKind};
    let Some(file) = facts.get_ts_facts(path) else {
        return Vec::new();
    };
    if !value_import_facts_complete(file) {
        used.files.push(None);
        return Vec::new();
    }
    let projection = ValueImportProjection {
        inputs,
        facts,
        resolver,
        indexes,
    };
    let mut edges = Vec::new();
    if inputs.plan.identifier_provenance {
        project_identifier_type_imports(&projection, path, file, &mut edges);
    }
    if file.value_flow.catalogs.reads.is_empty() {
        return edges;
    }
    let mut imports: FxHashMap<&str, Option<&ImportedBinding>> = fx_map();
    for import in file
        .imported_bindings
        .iter()
        .filter(|import| !import.is_type_only)
    {
        imports
            .entry(import.local.as_str())
            .and_modify(|binding| *binding = None)
            .or_insert(Some(import));
    }
    if imports.is_empty() {
        return edges;
    }
    let mut targets = fx_map();
    let mut decisions = fx_map();
    for read in file
        .value_flow
        .catalogs
        .reads
        .values()
        .filter(|read| read.scope == 0)
    {
        let Some(Some(import)) = imports.get(read.name.as_str()) else {
            continue;
        };
        if decisions
            .get(import.local.as_str())
            .is_some_and(|found| matches!(found, ImportedSelector::Value) || read.path.is_empty())
        {
            continue;
        }
        let target = targets.entry(import.specifier.as_str()).or_insert_with(|| {
            resolver
                .resolve(&import.specifier, path)
                .and_then(|target| inputs.graph_files.visible_path(&target))
        });
        let Some(target) = *target else { continue };
        let mut target = target.to_path_buf();
        let mut export = if import.kind == ImportedBindingKind::Namespace {
            String::new()
        } else {
            import.imported.clone()
        };
        let mut selector = import.local.clone();
        let mut members = read.path.iter();
        loop {
            let found = decisions.entry(selector.clone()).or_insert_with(|| {
                projection.selector((&target, &export), (path, &selector), &mut edges, used)
            });
            match found {
                ImportedSelector::Value => break,
                ImportedSelector::Namespace(namespace) => {
                    target = namespace.clone();
                    export.clear();
                }
                ImportedSelector::Missing => break,
            }
            let Some(member) = members
                .next()
                .filter(|member| !member.is_empty() && !member.contains('.'))
            else {
                break;
            };
            export.push_str(member);
            selector.push('.');
            selector.push_str(member);
        }
    }
    edges
}

fn value_import_facts_complete(file: &crate::codebase::ts_source::facts::TsFileFacts) -> bool {
    file.parse_error.is_none()
        && file.operational_error.is_none()
        && file.value_flow.incomplete_reason.is_none()
}

include!("value_import_resolution.rs");
include!("value_import_namespaces.rs");
include!("value_import_queries.rs");
include!("value_import_types.rs");
