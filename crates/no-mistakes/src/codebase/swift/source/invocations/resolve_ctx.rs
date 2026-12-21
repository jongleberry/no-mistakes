use super::resolve::FileResolveCtx;
use super::resolve_helpers::{
    expand_typealias, lookup_local, lookup_member_local, repo_target, TargetPair,
};
use super::types::{SwiftCallKind, SwiftInvocation, SwiftLocalKind};
use crate::codebase::dependencies::extract::InvocationKind;
use crate::codebase::dependencies::graph::ResolvedCallTarget;

impl FileResolveCtx<'_> {
    pub(super) fn resolve(&self, inv: &SwiftInvocation) -> TargetPair {
        match &inv.kind {
            SwiftCallKind::Bare { name } => self.resolve_bare(inv, name),
            SwiftCallKind::Member {
                receiver_chain,
                receiver_constructed_type,
                is_self,
                member,
            } => self.resolve_member(
                inv,
                receiver_chain,
                receiver_constructed_type.as_deref(),
                *is_self,
                member,
            ),
            SwiftCallKind::Unknown => (ResolvedCallTarget::Unknown, None, InvocationKind::Call),
        }
    }

    fn resolve_bare(&self, inv: &SwiftInvocation, name: &str) -> TargetPair {
        let invs = &self.file.invocations;
        if let Some(local) = lookup_local(invs, self.locals_index, inv.block_id, name, inv.start_byte) {
            return match &local.kind {
                SwiftLocalKind::LocalFn { canonical_scope } => repo_target(
                    &self.file.path,
                    &self.file.path,
                    None,
                    canonical_scope,
                    InvocationKind::Call,
                ),
                SwiftLocalKind::Value { .. } => {
                    (ResolvedCallTarget::Unknown, None, InvocationKind::Call)
                }
            };
        }
        let expanded = expand_typealias(invs, self.typealiases_index, inv.block_id, name);
        if let Some((mod_or_ty, sym)) = expanded.split_once('.') {
            if self.is_module_name(mod_or_ty) {
                return self.resolve_qualified(mod_or_ty, sym, InvocationKind::Construct);
            }
            if let Some(found) = self.lookup_visible_type(&expanded) {
                return found;
            }
            return (ResolvedCallTarget::Unknown, None, InvocationKind::Construct);
        }
        if let Some(owner) = &inv.owner_type {
            if let Some(found) =
                self.lookup_visible_decl(&format!("{owner}.{expanded}"), InvocationKind::Call)
            {
                return found;
            }
        }
        if let Some(found) = self.lookup_visible_decl(&expanded, InvocationKind::Call) {
            return found;
        }
        if let Some(found) = self.lookup_visible_type(&expanded) {
            return found;
        }
        if let Some(si) = invs.scoped_imports.iter().find(|s| s.symbol == expanded) {
            return self.resolve_qualified(&si.module, &si.symbol, InvocationKind::Call);
        }
        (ResolvedCallTarget::Unknown, None, InvocationKind::Call)
    }

    fn resolve_member(
        &self,
        inv: &SwiftInvocation,
        chain: &[String],
        constructed: Option<&str>,
        is_self: bool,
        member: &str,
    ) -> TargetPair {
        let invs = &self.file.invocations;
        let kind = if member == "init" {
            InvocationKind::Construct
        } else {
            InvocationKind::Call
        };
        let owner_expr = if is_self && chain.is_empty() {
            inv.owner_type.clone()
        } else if is_self {
            match chain {
                [prop] => lookup_member_local(invs, self.locals_index, inv.block_id, prop)
                    .and_then(|b| match &b.kind {
                        SwiftLocalKind::Value { type_name } => type_name
                            .as_deref()
                            .map(|t| expand_typealias(invs, self.typealiases_index, inv.block_id, t)),
                        SwiftLocalKind::LocalFn { .. } => None,
                    }),
                _ => None,
            }
        } else if let Some(ty) = constructed {
            Some(expand_typealias(invs, self.typealiases_index, inv.block_id, ty))
        } else if let [ident] = chain {
            if let Some(local) = lookup_local(invs, self.locals_index, inv.block_id, ident, inv.start_byte) {
                match &local.kind {
                    SwiftLocalKind::Value { type_name } => type_name
                        .as_deref()
                        .map(|t| expand_typealias(invs, self.typealiases_index, inv.block_id, t)),
                    SwiftLocalKind::LocalFn { .. } => None,
                }
            } else {
                Some(expand_typealias(invs, self.typealiases_index, inv.block_id, ident))
            }
        } else if let Some(head) = chain.first() {
            if lookup_local(invs, self.locals_index, inv.block_id, head, inv.start_byte).is_some() {
                None
            } else {
                Some(expand_typealias(invs, self.typealiases_index, inv.block_id, &chain.join(".")))
            }
        } else {
            None
        };
        let Some(owner) = owner_expr else {
            return (ResolvedCallTarget::Unknown, None, kind);
        };
        if let Some((head, tail)) = owner.split_once('.') {
            if self.is_module_name(head) {
                return self.resolve_qualified(head, &format!("{tail}.{member}"), kind);
            }
        }
        if self.is_module_name(&owner) {
            return self.resolve_qualified(&owner, member, kind);
        }
        if let Some(found) = self.lookup_visible_decl(&format!("{owner}.{member}"), kind) {
            return found;
        }
        if member == "init" {
            if let Some(found) = self.lookup_visible_type(&owner) {
                return found;
            }
        }
        (ResolvedCallTarget::Unknown, None, kind)
    }

    fn resolve_qualified(&self, module: &str, symbol: &str, kind: InvocationKind) -> TargetPair {
        if self.visible_targets.iter().any(|t| t == module) {
            if let Some(candidates) = self
                .decls_by_target
                .get(&(Some(module.to_string()), symbol.to_string()))
            {
                if let [(target_file, scope)] = candidates.as_slice() {
                    return repo_target(&self.file.path, target_file, Some(module), scope, kind);
                }
            }
            if kind == InvocationKind::Construct {
                if let Some(candidates) = self
                    .decls_by_target
                    .get(&(Some(module.to_string()), format!("{symbol}.init")))
                {
                    if let [(target_file, scope)] = candidates.as_slice() {
                        return repo_target(&self.file.path, target_file, Some(module), scope, kind);
                    }
                }
            }
            if let Some(files) = self
                .types_by_target
                .get(&(Some(module.to_string()), symbol.to_string()))
            {
                if let [target_file] = files.as_slice() {
                    return repo_target(
                        &self.file.path,
                        target_file,
                        Some(module),
                        symbol,
                        InvocationKind::Construct,
                    );
                }
            }
        }
        if self.file.imports.iter().any(|imp| imp == module)
            || self.file.invocations.scoped_imports.iter().any(|si| si.module == module)
        {
            return (
                ResolvedCallTarget::ModuleExport {
                    specifier: module.to_string(),
                    export_path: symbol.to_string(),
                    repository_target: None,
                    callable_id: None,
                },
                None,
                kind,
            );
        }
        (ResolvedCallTarget::Unknown, None, kind)
    }
}
