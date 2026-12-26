use super::super::super::syntax::ScopedPath;
use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::codebase::lang_frontends::RustMembers;
use crate::fx::{fx_map, FxHashMap};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// Maps `owner_decl_file -> type_name -> member_name -> impl_files`.
pub(super) type ImplIndex<'a, 'm> =
    FxHashMap<&'a Path, FxHashMap<&'m str, FxHashMap<&'m str, Vec<&'a Path>>>>;

pub(super) fn build_impl_index<'a, 'm>(
    names: &Names<'a>,
    rust_members: &'m BTreeMap<PathBuf, RustMembers>,
) -> ImplIndex<'a, 'm> {
    let mut index: ImplIndex<'a, 'm> = fx_map();
    for (file, members) in rust_members {
        if members.impl_members.is_empty() {
            continue;
        }
        let Some((&impl_file, parsed)) = names.parsed.get_key_value(file.as_path()) else {
            continue;
        };
        let mut resolved: FxHashMap<&'m str, BTreeSet<&'a Path>> = fx_map();
        let root_nodes = names.mounts.get(impl_file).and_then(|m| m.get(&Vec::new()));
        let mut trace = Trace::new(names);
        for (member, owner) in &members.impl_members {
            let owners = resolved.entry(owner.as_str()).or_insert_with(|| {
                let mut found_files = BTreeSet::new();
                let path = ScopedPath {
                    block: None,
                    scope: Vec::new(),
                    segments: vec![owner.clone()],
                    absolute: false,
                    import: Some(false),
                    use_line: None,
                    macro_call: false,
                };
                for &node in root_nodes.into_iter().flatten() {
                    if let Some(hits) = trace.resolve(node, impl_file, &path, Kind::Other) {
                        for hit in hits {
                            if let Found::Item(decl_file, _) = hit {
                                found_files.insert(decl_file);
                            }
                        }
                    }
                    trace.files.clear();
                    trace.hops.clear();
                }
                if found_files.is_empty() && parsed.decls.iter().any(|d| d.name == *owner) {
                    found_files.insert(impl_file);
                }
                found_files
            });
            for &decl_file in owners.iter() {
                index
                    .entry(decl_file)
                    .or_default()
                    .entry(owner.as_str())
                    .or_default()
                    .entry(member.as_str())
                    .or_default()
                    .push(impl_file);
            }
        }
    }
    index
}
