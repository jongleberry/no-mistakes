//! An instance method can exclude a possible extension only after lookup
//! identifies its owner. Types without the method participate in lookup too.
use super::super::resolve_helpers::namespace_visible;
use super::{CSharpCallKind, CSharpInvocation, DotnetFileFacts, Index};
use crate::codebase::dotnet::DotnetFactMap;
use crate::fx::FxHashMap;
use std::collections::BTreeSet;
use std::path::PathBuf;

#[derive(Default)]
pub(super) struct Owners<'a> {
    types: FxHashMap<&'a str, Vec<&'a DotnetFileFacts>>,
    aliases: FxHashMap<&'a PathBuf, BTreeSet<&'a str>>,
}

impl<'a> Owners<'a> {
    pub(super) fn add(&mut self, facts: &'a DotnetFactMap, file: &'a DotnetFileFacts) {
        for name in &file.invocations.type_decls {
            self.types.entry(name).or_default().push(file);
        }
        for project in file.compilations(facts) {
            for alias in file
                .invocations
                .using_aliases
                .iter()
                .filter(|a| a.is_global)
            {
                self.aliases
                    .entry(project)
                    .or_default()
                    .insert(&alias.alias);
            }
        }
    }

    fn find(
        &self,
        facts: &DotnetFactMap,
        fq: &str,
        file: &DotnetFileFacts,
        allowed: &BTreeSet<PathBuf>,
    ) -> Option<&'a str> {
        let (&name, declarations) = self.types.get_key_value(fq)?;
        declarations
            .iter()
            .any(|other| {
                other.path == file.path
                    || (other.compilations(facts).any(|p| allowed.contains(p))
                        && !other.invocations.file_local_types.iter().any(|t| t == fq))
            })
            .then_some(name)
    }
}

impl<'a> Index<'a> {
    pub(super) fn receiver_owner(
        &self,
        facts: &DotnetFactMap,
        file: &DotnetFileFacts,
        call: &CSharpInvocation,
        ty: &str,
        allowed: &BTreeSet<PathBuf>,
    ) -> Option<&'a str> {
        let ns = call.namespace.as_deref();
        let find = |fq: &str| self.owners.find(facts, fq, file, allowed);
        if matches!(&call.kind, CSharpCallKind::Member { is_this: true, receiver_chain, .. } if receiver_chain.is_empty())
        {
            return find(&qualified(ns, ty));
        }
        let projects = || file.compilations(facts);
        // A visible alias can point outside this repository. Never substitute
        // an unrelated imported type for the alias.
        let head = ty.split('.').next()?;
        if projects().any(|project| {
            self.owners
                .aliases
                .get(project)
                .is_some_and(|set| set.contains(head))
        }) || file.invocations.using_aliases.iter().any(|alias| {
            alias.alias == head
                && namespace_visible(alias.enclosing_namespace.as_deref(), alias.is_global, ns)
        }) {
            return None;
        }
        // Walk the containing type chain first, then its namespace parents.
        let owner = call.owner_type.as_deref().map(|name| qualified(ns, name));
        let mut scope = owner.as_deref().or(ns);
        while let Some(prefix) = scope {
            if let Some(owner) = find(&qualified(scope, ty)) {
                return Some(owner);
            }
            scope = prefix.rsplit_once('.').map(|(parent, _)| parent);
        }
        if let Some(owner) = find(ty) {
            return Some(owner);
        }
        let local = file
            .invocations
            .namespace_usings
            .iter()
            .filter(|u| namespace_visible(u.enclosing_namespace.as_deref(), u.is_global, ns))
            .map(|u| (u.namespace.as_str(), u.conditional));
        let global = projects().flat_map(|project| {
            let imports = self.globals.get(project).into_iter().flatten().copied();
            let implicit = facts
                .projects
                .get(project)
                .into_iter()
                .flat_map(|p| &p.usings)
                .map(|name| (name.as_str(), false));
            imports.chain(implicit)
        });
        let mut resolved = None;
        for (import, conditional) in local.chain(global) {
            if let Some(candidate) = find(&qualified(Some(import), ty)) {
                if conditional || resolved.is_some_and(|other| other != candidate) {
                    return None;
                }
                resolved = Some(candidate);
            }
        }
        resolved
    }
}

impl Index<'_> {
    pub(super) fn visible_in(
        &self,
        facts: &DotnetFactMap,
        file: &DotnetFileFacts,
        ns: Option<&str>,
        owner_fq: Option<&str>,
        call: &CSharpInvocation,
    ) -> Option<bool> {
        let call_ns = call.namespace.as_deref();
        if namespace_visible(ns, false, call_ns) {
            return Some(true);
        }
        let imported = |name: &str, cond: bool, static_using: bool| {
            let imports = if static_using {
                &self.global_statics
            } else {
                &self.globals
            };
            file.compilations(facts).any(|p| {
                (!cond
                    && facts
                        .projects
                        .get(p)
                        .is_some_and(|proj| proj.usings.contains(name)))
                    || imports
                        .get(p)
                        .is_some_and(|set| set.contains(&(name, cond)))
            })
        };
        let ns_match = |cond: bool| {
            ns.is_some_and(|ns| {
                imported(ns, cond, false)
                    || file.invocations.namespace_usings.iter().any(|u| {
                        u.conditional == cond
                            && u.namespace == ns
                            && namespace_visible(
                                u.enclosing_namespace.as_deref(),
                                u.is_global,
                                call_ns,
                            )
                    })
            })
        };
        let static_match = |cond: bool| {
            owner_fq.is_some_and(|fq| {
                imported(fq, cond, true)
                    || file.invocations.static_usings.iter().any(|u| {
                        u.conditional == cond
                            && super::static_target_matches(
                                &u.target,
                                u.enclosing_namespace.as_deref(),
                                fq,
                            )
                            && namespace_visible(
                                u.enclosing_namespace.as_deref(),
                                u.is_global,
                                call_ns,
                            )
                    })
            })
        };
        if ns_match(false) || static_match(false) {
            Some(true)
        } else if ns_match(true) || static_match(true) {
            Some(false)
        } else {
            None
        }
    }
}

fn qualified(ns: Option<&str>, ty: &str) -> String {
    ns.map_or_else(|| ty.to_owned(), |ns| format!("{ns}.{ty}"))
}
