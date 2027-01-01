use super::fragments::{Catalog, Fragment};
use super::modules::module_file;
use super::source_text::file_text;
use super::tags::{exported_name, imported_with_kind};
use super::text::{export_alias_local, import_specifier};
use super::visible::{visible, visible_all};
use no_mistakes_core::codebase::check_facts::CheckFactMap;
use no_mistakes_core::codebase::dependencies::extract::{ImportKind, ImportedBindingKind};
use no_mistakes_core::codebase::dependencies::graph::{DepGraph, TsFactLookup};
use no_mistakes_core::codebase::ts_source::facts::TsFileFacts;
use std::path::{Path, PathBuf};

type NamedLoad<'a> = (&'a str, ImportKind);

pub(super) fn hop(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    spec: &str,
    name: &str,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    hop_kind(
        catalog,
        graph,
        facts,
        module,
        spec,
        (name, ImportKind::Static),
        stack,
    )
}

pub(super) fn hop_kind(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    spec: &str,
    named: NamedLoad,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    module_file(graph, facts, catalog, module, spec, named.1)
        .map(|next| visible(catalog, graph, facts, &next, named.0, stack))
        .unwrap_or_default()
}

pub(super) fn source_alias(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    ts: &TsFileFacts,
    name: &str,
    stack: &mut Vec<(PathBuf, String)>,
) -> Vec<Fragment> {
    if let Some(found) = alias_from_facts(catalog, graph, facts, module, ts, name, stack) {
        return found;
    }
    let owned = file_text(ts, catalog.sources, module);
    let Some(source) = owned.as_deref() else {
        return Vec::new();
    };
    let Some(local) = export_alias_local(source, name) else {
        return Vec::new();
    };
    let Some(spec) = import_specifier(source, local) else {
        return Vec::new();
    };
    if star_import(source, local) {
        return reexported_namespace(catalog, graph, facts, module, spec, ImportKind::Static);
    }
    hop(catalog, graph, facts, module, spec, local, stack)
}

fn alias_from_facts(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    ts: &TsFileFacts,
    name: &str,
    stack: &mut Vec<(PathBuf, String)>,
) -> Option<Vec<Fragment>> {
    let export = ts.exported_bindings.iter().find(|binding| {
        binding.specifier.is_none() && binding.exported == name && binding.local != name
    })?;
    let (import, kind) = imported_with_kind(ts, &export.local)?;
    if import.kind == ImportedBindingKind::Namespace {
        return Some(reexported_namespace(
            catalog,
            graph,
            facts,
            module,
            &import.specifier,
            kind,
        ));
    }
    Some(hop_kind(
        catalog,
        graph,
        facts,
        module,
        &import.specifier,
        (&exported_name(import), kind),
        stack,
    ))
}

fn reexported_namespace(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    spec: &str,
    kind: ImportKind,
) -> Vec<Fragment> {
    module_file(graph, facts, catalog, module, spec, kind)
        .map(|next| visible_all(catalog, graph, facts, &next, &mut Vec::new()))
        .unwrap_or_default()
}

fn star_import(source: &str, local: &str) -> bool {
    let marker = format!("import * as {local}");
    source.lines().any(|line| {
        let line = line.trim();
        line.starts_with(&marker)
            && line[marker.len()..]
                .chars()
                .next()
                .is_some_and(|ch| ch.is_whitespace())
    })
}

pub(super) fn star_fragments(
    catalog: &Catalog,
    graph: Option<&DepGraph>,
    facts: &CheckFactMap,
    module: &Path,
    blocked: &[String],
    stack: &mut Vec<PathBuf>,
) -> Vec<Fragment> {
    if stack.iter().any(|seen| seen == module) {
        return Vec::new();
    }
    let Some(ts) = facts.get_ts_facts(module) else {
        return Vec::new();
    };
    stack.push(module.to_path_buf());
    let mut found = Vec::new();
    for binding in &ts.exported_bindings {
        if binding.exported == "default" || blocked.iter().any(|name| name == &binding.exported) {
            continue;
        }
        found.extend(visible(
            catalog,
            graph,
            facts,
            module,
            &binding.exported,
            &mut Vec::new(),
        ));
    }
    let mut next_blocked = blocked.to_vec();
    next_blocked.extend(
        ts.exported_bindings
            .iter()
            .map(|binding| binding.exported.clone()),
    );
    for spec in &ts.star_reexport_specifiers {
        if let Some(next) = module_file(graph, facts, catalog, module, spec, ImportKind::Static) {
            found.extend(star_fragments(
                catalog,
                graph,
                facts,
                &next,
                &next_blocked,
                stack,
            ));
        }
    }
    stack.pop();
    found
}
