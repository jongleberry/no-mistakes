use super::super::names::Names;
use super::{Found, Kind, Trace};
use crate::fx::{fx_map, FxHashMap};
use std::path::Path;

use super::owners::{known_argument, Aliases, Owner};

type Members<'a> = FxHashMap<&'a str, Vec<(Option<&'a str>, &'a Path)>>;

pub(super) struct ImplIndex<'a> {
    aliases: Aliases<'a>,
    members: FxHashMap<Owner<'a>, Members<'a>>,
    uncertain: FxHashMap<Owner<'a>, Members<'a>>,
}

impl<'a> ImplIndex<'a> {
    pub(super) fn collect(&self, owner: Owner<'a>, name: &str, trace: &mut Trace<'_, 'a>) {
        let mut walk = self.aliases.walk((owner, None));
        let mut resolved = false;
        for (key, arg) in walk.by_ref() {
            resolved = true;
            if let Some(entries) = self.members.get(&key).and_then(|m| m.get(name)) {
                for &(expected, file) in entries {
                    if arg
                        .zip(expected)
                        .is_none_or(|(actual, required)| actual == required)
                    {
                        trace.files.push(file);
                        trace.hops.push((file, name.to_owned()));
                    }
                }
            }
        }
        if !resolved {
            // A caller can enter the implementation's cycle through another alias.
            for (key, _) in walk.seen {
                if let Some(entries) = self.uncertain.get(&key).and_then(|m| m.get(name)) {
                    for &(_, file) in entries {
                        trace.uncertain.insert((file.to_owned(), name.to_owned()));
                    }
                }
            }
        }
    }

    fn record(
        &mut self,
        key: Owner<'a>,
        arg: Option<&'a str>,
        members: &'a [String],
        file: &'a Path,
    ) {
        let mut walk = self.aliases.walk((key, arg));
        let mut resolved = false;
        for (owner, argument) in walk.by_ref() {
            resolved = true;
            let by_member = self.members.entry(owner).or_default();
            for member in members {
                by_member.entry(member).or_default().push((argument, file));
            }
        }
        if !resolved {
            for (owner, _) in walk.seen {
                let by_member = self.uncertain.entry(owner).or_default();
                for member in members {
                    by_member.entry(member).or_default().push((None, file));
                }
            }
        }
    }
}

pub(super) fn build_impl_index<'a>(names: &Names<'a>) -> ImplIndex<'a> {
    let mut index = ImplIndex {
        aliases: Aliases::new(names),
        uncertain: fx_map(),
        members: fx_map(),
    };
    let mut trace = Trace::new(names);
    for (&impl_file, &parsed) in &names.parsed {
        let Some(mounts) = names.mounts.get(impl_file) else {
            continue;
        };
        for (owner_path, members, arg) in &parsed.inherent_impls {
            let Some(nodes) = mounts.get(&owner_path.scope) else {
                continue;
            };
            for &node in nodes {
                let fixed = known_argument(names, node, arg.as_deref());
                if let Some(hits) = trace.resolve(node, impl_file, owner_path, Kind::Other) {
                    for hit in hits {
                        if let Found::Item(_, type_name, module) = hit {
                            index.record((module, type_name), fixed, members, impl_file);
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
