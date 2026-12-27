use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

// Module identity distinguishes same-named aliases in inline modules.
type Owner<'a> = (usize, &'a str);
type Members<'a> = FxHashMap<&'a str, Vec<&'a Path>>;

type Aliases<'a> = FxHashMap<Owner<'a>, Vec<Owner<'a>>>;

pub(super) struct ImplIndex<'a> {
    aliases: Aliases<'a>,
    members: FxHashMap<Owner<'a>, Members<'a>>,
}

impl<'a> ImplIndex<'a> {
    pub(super) fn members<'b>(
        &'b self,
        node: usize,
        name: &'a str,
        member: &'b str,
    ) -> impl Iterator<Item = &'a Path> + 'b {
        owners(&self.aliases, (node, name))
            .filter_map(move |owner| self.members.get(&owner)?.get(member))
            .flatten()
            .copied()
    }
}

// A module can declare a different alias for each target configuration.
// Follow every branch once, stopping cycles without choosing a configuration.
fn owners<'a, 'b>(
    aliases: &'b Aliases<'a>,
    key: Owner<'a>,
) -> impl Iterator<Item = Owner<'a>> + 'b {
    let mut pending = Vec::new();
    let mut seen = crate::fx::fx_set();
    let mut current = Some(key);
    std::iter::from_fn(move || loop {
        let owner = current.take().or_else(|| pending.pop())?;
        let Some(next) = aliases.get(&owner) else {
            return Some(owner);
        };
        if seen.insert(owner) {
            pending.extend(next.iter().copied());
        }
    })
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
                            for owner in owners(&index.aliases, (module, type_name)) {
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
                }
                trace.files.clear();
                trace.hops.clear();
            }
        }
    }
    index
}

fn resolve_aliases<'a>(names: &Names<'a>) -> Aliases<'a> {
    let mut aliases: Aliases = fx_map();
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
                for hit in hits {
                    if let Found::Item(_, name, owner) = hit {
                        aliases
                            .entry((node, alias.as_str()))
                            .or_default()
                            .push((owner, name));
                    }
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
