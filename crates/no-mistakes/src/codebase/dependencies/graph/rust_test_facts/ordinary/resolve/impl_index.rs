use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

// Module identity distinguishes same-named aliases in inline modules.
type Owner<'a> = (usize, &'a str);
type Members<'a> = FxHashMap<&'a str, Vec<&'a Path>>;

#[derive(Default)]
pub(super) struct ImplIndex<'a> {
    aliases: FxHashMap<Owner<'a>, Owner<'a>>,
    members: FxHashMap<Owner<'a>, Members<'a>>,
}

impl<'a> ImplIndex<'a> {
    // Bound the walk even for cyclic declarations in incomplete source.
    fn owner(&self, mut key: Owner<'a>) -> Option<Owner<'a>> {
        for _ in 0..=self.aliases.len() {
            let Some(&next) = self.aliases.get(&key) else {
                return Some(key);
            };
            key = next;
        }
        None
    }

    pub(super) fn members(&self, node: usize, name: &'a str, member: &str) -> Option<&[&'a Path]> {
        self.members
            .get(&self.owner((node, name))?)?
            .get(member)
            .map(Vec::as_slice)
    }
}

pub(super) fn build_impl_index<'a>(names: &Names<'a>) -> ImplIndex<'a> {
    let mut index = ImplIndex {
        aliases: resolve_aliases(names),
        members: fx_map(),
    };
    let mut trace = Trace::new(names);
    for (&impl_file, &parsed) in &names.parsed {
        let Some(mounts) = names.mounts.get(impl_file) else {
            continue;
        };
        for (owner_path, members) in &parsed.inherent_impls {
            let Some(nodes) = mounts.get(&owner_path.scope) else {
                continue;
            };
            for &node in nodes {
                if let Some(hits) = trace.resolve(node, impl_file, owner_path, Kind::Other) {
                    for hit in hits {
                        if let Found::Item(_, type_name, module) = hit {
                            let Some(owner) = index.owner((module, type_name)) else {
                                continue;
                            };
                            let by_member = index.members.entry(owner).or_default();
                            for member in members {
                                let files = by_member.entry(member.as_str()).or_default();
                                if !files.contains(&impl_file) {
                                    files.push(impl_file);
                                }
                            }
                        }
                    }
                }
                trace.files.clear();
                trace.hops.clear();
            }
        }
    }
    index
}

fn resolve_aliases<'a>(names: &Names<'a>) -> FxHashMap<Owner<'a>, Owner<'a>> {
    let mut aliases = fx_map();
    for (&file, parsed) in &names.parsed {
        let Some(mounts) = names.mounts.get(file) else {
            continue;
        };
        for (alias, path) in &parsed.type_aliases {
            if path.block.is_some() {
                continue;
            }
            for &node in mounts.get(&path.scope).into_iter().flatten() {
                let Some(hits) = Trace::new(names).resolve(node, file, path, Kind::Other) else {
                    continue;
                };
                if let [Found::Item(_, name, owner)] = hits.as_slice() {
                    aliases.insert((node, alias.as_str()), (*owner, *name));
                }
            }
        }
    }
    aliases
}

pub(super) fn filter_pure_reexports(
    links: &[(std::path::PathBuf, super::Targets)],
    facts: &mut crate::codebase::lang_frontends::LangFactMap,
) {
    let trait_targets: crate::fx::FxHashSet<(&Path, &str)> = facts
        .files
        .iter()
        .flat_map(|(path, file)| {
            file.declarations
                .iter()
                .zip(&file.declaration_kinds)
                .filter(|(_, kind)| matches!(**kind, "interface" | "re-export"))
                .map(move |(name, _)| (path.as_path(), name.as_str()))
        })
        .collect();
    let kept: Vec<_> = links
        .iter()
        .map(|(file_path, targets)| {
            let has_method = facts
                .rust_members
                .get(file_path)
                .is_some_and(|m| !m.method_calls.is_empty());
            let pure = targets
                .pure_reexports
                .iter()
                .filter(|(src, orig, _)| {
                    !has_method || !trait_targets.contains(&(src.as_path(), orig.as_str()))
                })
                .cloned()
                .collect::<Vec<_>>();
            (file_path.clone(), pure)
        })
        .collect();
    for (file_path, pure) in kept {
        if let Some(members) = facts.rust_members.get_mut(&file_path) {
            members.pure_reexports = pure;
        }
    }
}
