use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::codebase::dependencies::graph::rust_test_facts::syntax::ScopedPath;
use crate::codebase::lang_frontends::declaration_lines::ReExportAlias;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

pub(super) fn file_re_exports<'a>(
    names: &Names<'a>,
    file: &'a Path,
    aliases: &'a [ReExportAlias],
) -> Vec<(bool, Vec<PathBuf>)> {
    let Some(mounts) = names.mounts.get(file) else {
        return vec![(false, Vec::new()); aliases.len()];
    };
    aliases
        .iter()
        .map(|alias| resolve_alias(names, file, mounts, alias))
        .collect()
}

fn resolve_alias<'a>(
    names: &Names<'a>,
    file: &'a Path,
    mounts: &FxHashMap<Vec<String>, Vec<usize>>,
    alias: &'a ReExportAlias,
) -> (bool, Vec<PathBuf>) {
    let Some(nodes) = mounts.get(&alias.scope).filter(|nodes| !nodes.is_empty()) else {
        return (false, Vec::new());
    };
    let Some((last, prefix)) = alias.segments.split_last() else {
        return (false, Vec::new());
    };
    let mut targets: BTreeSet<&'a Path> = BTreeSet::new();
    let mut all_resolved = true;
    for &node in nodes {
        all_resolved &= resolve_in_node(names, file, node, alias, prefix, last, &mut targets);
    }
    (
        all_resolved,
        targets.into_iter().map(Path::to_owned).collect(),
    )
}

fn resolve_in_node<'a>(
    names: &Names<'a>,
    file: &'a Path,
    node: usize,
    alias: &'a ReExportAlias,
    prefix: &[String],
    last: &str,
    targets: &mut BTreeSet<&'a Path>,
) -> bool {
    if prefix.is_empty() {
        let path = scoped_path(alias, alias.segments.clone());
        let mut trace = Trace::new(names);
        let Some(hits) = trace
            .resolve(node, file, &path, Kind::Any)
            .filter(|hits| !hits.is_empty())
        else {
            return false;
        };
        collect_hits(names, &hits, &trace.files, file, targets);
        return true;
    }
    let path = scoped_path(alias, prefix.to_vec());
    let mut trace = Trace::new(names);
    let Some(parents) = trace
        .resolve(node, file, &path, Kind::Prefix)
        .filter(|parents| !parents.is_empty())
    else {
        return false;
    };
    let mut matched = false;
    for parent in parents {
        matched |= resolve_parent(names, file, parent, last, targets);
    }
    matched
}

fn resolve_parent<'a>(
    names: &Names<'a>,
    file: &'a Path,
    parent: Found<'a>,
    last: &str,
    targets: &mut BTreeSet<&'a Path>,
) -> bool {
    match parent {
        Found::Item(item_file, _, _) => {
            if item_file != file {
                targets.insert(item_file);
            }
            true
        }
        Found::Module(mod_node) => resolve_in_module(names, file, mod_node, last, targets),
    }
}

fn resolve_in_module<'a>(
    names: &Names<'a>,
    file: &'a Path,
    mod_node: usize,
    last: &str,
    targets: &mut BTreeSet<&'a Path>,
) -> bool {
    let mut step = Trace::new(names);
    let mod_file = names.nodes[mod_node].file;
    match step.lookup(mod_node, last, Kind::Any, None, &mut Vec::new()) {
        Some(hits) if !hits.is_empty() => {
            collect_hits(names, &hits, &step.files, file, targets);
            if hits.iter().any(|hit| matches!(hit, Found::Module(_))) && mod_file != file {
                targets.insert(mod_file);
            }
            true
        }
        Some(_) => {
            collect_hits(names, &[], &step.files, file, targets);
            false
        }
        None => {
            let opaque = names
                .parsed
                .get(mod_file)
                .is_none_or(|parsed| parsed.opaque_item);
            if opaque && mod_file != file {
                targets.insert(mod_file);
                true
            } else {
                false
            }
        }
    }
}

fn collect_hits<'a>(
    names: &Names<'a>,
    hits: &[Found<'a>],
    hops: &[&'a Path],
    file: &Path,
    targets: &mut BTreeSet<&'a Path>,
) {
    for &hit in hits {
        let target = match hit {
            Found::Item(item_file, _, _) => item_file,
            Found::Module(mod_node) => names.nodes[mod_node].file,
        };
        if target != file {
            targets.insert(target);
        }
    }
    for &hop in hops {
        if hop != file {
            targets.insert(hop);
        }
    }
}

fn scoped_path(alias: &ReExportAlias, segments: Vec<String>) -> ScopedPath {
    ScopedPath {
        block: None,
        scope: alias.scope.clone(),
        segments,
        absolute: alias.absolute,
        import: Some(true),
        use_line: Some(alias.line),
        macro_call: false,
    }
}
