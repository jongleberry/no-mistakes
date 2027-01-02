//! A spread into an opaque component is harmless if every use of the
//! forwarding component omits the key. Never infer presence at the spread.
use super::super::exports::{export_name, Modules};
use no_mistakes_core::codebase::dependencies::{extract::ImportKind, graph::NodeId};
use no_mistakes_core::codebase::ts_source::facts::cross_module::jsx::{
    Attribute, FileFacts, Shape, Site, Tag,
};
use no_mistakes_core::codebase::ts_symbols::ExportKind;
use oxc_semantic::SymbolId;
use std::path::Path;

pub(super) fn omitted(
    modules: &Modules<'_>,
    path: &Path,
    file: &FileFacts,
    site: &Site,
    name: &str,
) -> bool {
    // JSX can supply children without an opening-tag attribute.
    if name == "children" {
        return false;
    }
    let mut spreads = site
        .attrs
        .iter()
        .filter(|attr| matches!(attr, Attribute::Spread { .. }));
    let Some(Attribute::Spread {
        shape: Shape::Binding(id),
        ..
    }) = spreads.next()
    else {
        return false;
    };
    let Some(input) = file.inputs.get(id) else {
        return false;
    };
    spreads.next().is_none()
        && !site
            .attrs
            .iter()
            .any(|a| matches!(a, Attribute::Key(k) if k == name))
        && callers(modules, path, file, input.owner, name).is_some_and(|count| count > 0)
}

fn callers(
    modules: &Modules<'_>,
    path: &Path,
    file: &FileFacts,
    owner: SymbolId,
    key: &str,
) -> Option<usize> {
    let (symbols, _) = modules.file(path)?;
    let mut names = symbols.exports.iter().filter(|export| {
        !export.is_type_only
            && !matches!(export.kind, ExportKind::ReExport { .. })
            && file
                .roots
                .get(export.local.as_ref().unwrap_or(&export.name))
                == Some(&owner)
    });
    let name = export_name(names.next()?);
    if names.next().is_some() || symbols.incomplete_cjs_exports {
        return None;
    }
    let mut count = reads(file, owner, key)?;
    for (node, _) in modules.graph.dependents_of_node(&NodeId::file(path))? {
        let caller = node.as_file()?;
        if modules
            .graph
            .glob_targets(caller)
            .iter()
            .any(|glob| glob.target == path)
        {
            return None;
        }
        let (symbols, _) = modules.file(caller)?;
        let ts = &modules.facts.ts.get(caller)?.ts;
        // A reverse edge with no matching import record (for example a
        // glob) may expose the whole module. It cannot certify absence.
        let mut matched = false;
        for import in &ts.imports {
            if modules.graph.resolved_runtime_import_file_for_kind(
                caller,
                &import.specifier,
                import.kind,
            ) != Some(path)
            {
                continue;
            }
            matched = true;
            if import.kind == ImportKind::Type {
                continue;
            }
            if import.kind != ImportKind::Static || import.re_export {
                return None;
            }
            for binding in symbols
                .imports
                .iter()
                .filter(|b| !b.is_type_only && b.source == import.specifier)
            {
                if binding.imported == "*" {
                    return None;
                }
                if binding.imported == name {
                    let (_, jsx) = modules.jsx(caller)?;
                    count += reads(jsx, *jsx.roots.get(&binding.local)?, key)?;
                }
            }
        }
        if !matched {
            return None;
        }
    }
    Some(count)
}

fn reads(file: &FileFacts, symbol: SymbolId, key: &str) -> Option<usize> {
    let count = *file.jsx_reads.get(&symbol)?;
    for site in &file.uses {
        if matches!(site.tag, Tag::Component(id, None) if id == symbol)
            && !site
                .attrs
                .iter()
                .all(|attr| matches!(attr, Attribute::Key(k) if k != key))
        {
            return None;
        }
    }
    Some(count)
}
