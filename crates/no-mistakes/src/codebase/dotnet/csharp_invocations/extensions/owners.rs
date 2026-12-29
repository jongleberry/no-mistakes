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
    pub(super) fn add(&mut self, file: &'a DotnetFileFacts) {
        for name in &file.invocations.type_decls {
            self.types.entry(name).or_default().push(file);
        }
        if let Some(project) = &file.project {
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
        fq: &str,
        file: &DotnetFileFacts,
        allowed: &BTreeSet<PathBuf>,
    ) -> Option<&'a str> {
        let (&name, declarations) = self.types.get_key_value(fq)?;
        declarations
            .iter()
            .any(|other| {
                other.path == file.path
                    || (other.project.as_ref().is_some_and(|p| allowed.contains(p))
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
        let find = |fq: &str| self.owners.find(fq, file, allowed);
        if matches!(&call.kind, CSharpCallKind::Member { is_this: true, receiver_chain, .. } if receiver_chain.is_empty())
        {
            return find(&qualified(ns, ty));
        }
        let project = file.project.as_ref()?;
        // A visible alias can point outside this repository. Never substitute
        // an unrelated imported type for the alias.
        let head = ty.split('.').next()?;
        if self
            .owners
            .aliases
            .get(project)
            .is_some_and(|set| set.contains(head))
            || file.invocations.using_aliases.iter().any(|alias| {
                alias.alias == head
                    && namespace_visible(alias.enclosing_namespace.as_deref(), alias.is_global, ns)
            })
        {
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
        let global = self
            .globals
            .get(project)
            .into_iter()
            .flatten()
            .copied()
            .chain(
                facts
                    .projects
                    .get(project)?
                    .usings
                    .iter()
                    .map(|name| (name.as_str(), false)),
            );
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

fn qualified(ns: Option<&str>, ty: &str) -> String {
    ns.map_or_else(|| ty.to_owned(), |ns| format!("{ns}.{ty}"))
}
