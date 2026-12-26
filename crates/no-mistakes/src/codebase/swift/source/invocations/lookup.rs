use super::index::Owner;
use super::resolve::FileResolveCtx;
use super::resolve_helpers::{lookup_local, repo_target};
use super::signature;
use super::types::{SwiftCallKind, SwiftLookup, TargetPair};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;

impl FileResolveCtx<'_> {
    fn static_receiver(&self) -> Option<bool> {
        let SwiftCallKind::Member {
            receiver_chain: chain,
            receiver_constructed_type,
            is_self,
            ..
        } = &self.inv.kind
        else {
            return None;
        };
        if *is_self && chain.is_empty() {
            return None;
        }
        if receiver_constructed_type.is_some() {
            return Some(false);
        }
        let head = chain.first()?;
        Some(
            !is_self
                && self.property(head).is_none()
                && lookup_local(
                    &self.file.invocations,
                    self.locals_index,
                    self.inv.block_id,
                    head,
                    self.inv.start_byte,
                )
                .is_none(),
        )
    }

    pub(super) fn lookup_visible_decl(&self, scope: &str, kind: InvocationKind) -> SwiftLookup {
        self.lookup(&self.for_symbol(scope), scope, kind)
    }

    pub(super) fn lookup(&self, ids: &[usize], scope: &str, kind: InvocationKind) -> SwiftLookup {
        let mut found = None;
        let mut declared = false;
        let receiver = self.static_receiver();
        // A module qualifier constrains the nominal type, while an imported
        // extension can supply its member from another module.
        let extensions = self
            .visible_targets
            .iter()
            .filter(|id| scope.contains('.') && !ids.contains(id));
        for &id in ids.iter().chain(extensions) {
            let Some(candidates) = self.index.decls.get(&id).and_then(|d| d.get(scope)) else {
                continue;
            };
            declared |= kind != InvocationKind::Construct
                || candidates.iter().any(|(_, decl, _)| !decl.extension_member);
            for &(path, decl, owner) in candidates {
                if decl.private && path != self.file.path {
                    continue;
                }
                if !signature::matches(&decl.params, &self.inv.args) {
                    continue;
                }
                declared = true;
                if let Some(ty) = &decl.owner_type {
                    if kind != InvocationKind::Construct
                        && receiver.is_some_and(|s| s != decl.is_static)
                    {
                        continue;
                    }
                    match owner {
                        Owner::Nominal(id) if Some(id) == self.index.type_owner(ids, ty) => {
                            let types = &self.index.types[&id][ty.as_str()];
                            if types.len() != 1 || !types[0].1.proven(decl) {
                                return SwiftLookup::Ambiguous;
                            }
                        }
                        // With no source declaration, only the same lexical
                        // import context establishes the external type identity.
                        Owner::External
                            if path == self.file.path
                                && ids.contains(&id)
                                && !self.index.has_type(ids, ty)
                                && !decl.dynamic => {}
                        _ => continue,
                    }
                }
                if found.is_some() {
                    return SwiftLookup::Ambiguous;
                }
                found = Some(repo_target(
                    &self.file.path,
                    path,
                    Some(self.index.modules.name(id)),
                    &decl.canonical_scope,
                    kind,
                ));
            }
        }
        match found {
            Some(pair) => SwiftLookup::Found(pair),
            None if declared => SwiftLookup::Ambiguous,
            None => SwiftLookup::NotFound,
        }
    }

    pub(super) fn lookup_visible_type(&self, ty: &str) -> SwiftLookup {
        self.construct(&self.for_symbol(ty), ty)
    }

    fn construct(&self, ids: &[usize], ty: &str) -> SwiftLookup {
        match self.lookup(ids, &format!("{ty}.init"), InvocationKind::Construct) {
            SwiftLookup::NotFound => {}
            other => return other,
        }
        let mut matches = ids.iter().flat_map(|&id| {
            self.index
                .types
                .get(&id)
                .and_then(|types| types.get(ty))
                .into_iter()
                .flatten()
                .map(move |(path, _)| (id, path))
        });
        let Some((id, path)) = matches.next() else {
            return SwiftLookup::NotFound;
        };
        if matches.next().is_some() {
            return SwiftLookup::Ambiguous;
        }
        SwiftLookup::Found(repo_target(
            &self.file.path,
            path,
            Some(self.index.modules.name(id)),
            ty,
            InvocationKind::Construct,
        ))
    }

    pub(super) fn resolve_qualified(
        &self,
        module: &str,
        symbol: &str,
        kind: InvocationKind,
    ) -> TargetPair {
        let modules = &self.index.modules;
        let mut ids: Vec<_> = self
            .visible_targets
            .iter()
            .copied()
            .filter(|&id| modules.name(id) == module)
            .collect();
        let scoped = self
            .file
            .invocations
            .scoped_imports
            .iter()
            .any(|s| s.module == module && symbol.split('.').next() == Some(&s.symbol));
        if ids.is_empty() && scoped {
            ids.extend(modules.scoped(self.visible_targets[0], module));
        }
        let unknown = (ResolvedCallTarget::Unknown, None, kind);
        let binary = matches!(ids.as_slice(), [id] if modules.binary(*id));
        if !ids.is_empty() && !binary {
            return match self.lookup(&ids, symbol, kind) {
                SwiftLookup::Found(pair) => pair,
                SwiftLookup::Ambiguous => unknown,
                SwiftLookup::NotFound => match self.construct(&ids, symbol) {
                    SwiftLookup::Found(pair) => pair,
                    _ => unknown,
                },
            };
        }
        if (binary || !modules.contains(module))
            && (scoped
                || self
                    .file
                    .invocations
                    .whole_module_imports
                    .iter()
                    .any(|m| m == module))
        {
            return (
                ResolvedCallTarget::ModuleExport {
                    specifier: module.into(),
                    export_path: symbol.into(),
                    repository_target: None,
                    callable_id: None,
                },
                None,
                kind,
            );
        }
        unknown
    }
}
