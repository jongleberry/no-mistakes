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
) -> Vec<Option<Vec<PathBuf>>> {
    let Some(mounts) = names.mounts.get(file) else {
        return vec![None; aliases.len()];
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
) -> Option<Vec<PathBuf>> {
    let nodes = mounts.get(&alias.scope).filter(|nodes| !nodes.is_empty())?;
    let (last, prefix) = alias.segments.split_last()?;
    let mut targets: BTreeSet<&'a Path> = BTreeSet::new();
    for &node in nodes {
        if prefix.is_empty() {
            let path = scoped_path(alias, alias.segments.clone());
            let mut trace = Trace::new(names);
            let hits = trace
                .resolve(node, file, &path, Kind::Any)
                .unwrap_or_default();
            collect_hits(names, &hits, &trace.files, file, &mut targets);
        } else {
            let path = scoped_path(alias, prefix.to_vec());
            let mut trace = Trace::new(names);
            let parents = trace
                .resolve(node, file, &path, Kind::Other)
                .unwrap_or_default();
            for parent in parents {
                match parent {
                    Found::Item(item_file, _) => {
                        if item_file != file {
                            targets.insert(item_file);
                        }
                    }
                    Found::Module(mod_node) => {
                        let mut step = Trace::new(names);
                        match step.lookup(mod_node, last, Kind::Any, None, &mut Vec::new()) {
                            Some(hits) => {
                                collect_hits(names, &hits, &step.files, file, &mut targets);
                                for hit in hits {
                                    if matches!(hit, Found::Module(_))
                                        && names.nodes[mod_node].file != file
                                    {
                                        targets.insert(names.nodes[mod_node].file);
                                    }
                                }
                            }
                            None => {
                                let mod_file = names.nodes[mod_node].file;
                                let opaque = names
                                    .parsed
                                    .get(mod_file)
                                    .is_none_or(|parsed| parsed.opaque_item);
                                if opaque && mod_file != file {
                                    targets.insert(mod_file);
                                }
                            }
                        }
                    }
                }
            }
        }
    }
    Some(targets.into_iter().map(Path::to_owned).collect())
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
            Found::Item(item_file, _) => item_file,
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
