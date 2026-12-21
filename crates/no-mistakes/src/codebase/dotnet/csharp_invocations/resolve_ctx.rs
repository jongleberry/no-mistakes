use super::resolve::FileResolveCtx;
use super::resolve_helpers::{lookup_local, split_external_target, TargetPair};
use super::types::{CSharpCallKind, CSharpInvocation, CSharpLocalKind};
use crate::codebase::dependencies::graph::ResolvedCallTarget;
use std::path::PathBuf;

impl FileResolveCtx<'_> {
    pub(super) fn resolve(&self, inv: &CSharpInvocation) -> TargetPair {
        match &inv.kind {
            CSharpCallKind::Bare { name } => self.resolve_bare(inv, name),
            CSharpCallKind::Member {
                receiver_chain,
                receiver_created_type,
                is_this,
                member,
            } => self.resolve_member(
                inv,
                receiver_chain,
                receiver_created_type.as_deref(),
                *is_this,
                member,
            ),
            CSharpCallKind::Construct { type_name } => self.resolve_construct(inv, type_name),
        }
    }

    fn resolve_bare(&self, inv: &CSharpInvocation, name: &str) -> TargetPair {
        if let Some(local) =
            lookup_local(&self.file.invocations, inv.block_id, name, inv.start_byte)
        {
            return match &local.kind {
                CSharpLocalKind::LocalFn { canonical_scope } => {
                    self.repo_target(&self.file.path, canonical_scope)
                }
                CSharpLocalKind::Value { .. } => (ResolvedCallTarget::Unknown, None),
            };
        }
        if let Some(owner) = &inv.owner_type {
            let fq = inv.namespace.as_ref().map_or_else(
                || format!("{owner}.{name}"),
                |ns| format!("{ns}.{owner}.{name}"),
            );
            if let Some(found) = self.lookup_repo_decl(&fq) {
                return found;
            }
        }
        for su in &self.file.invocations.static_usings {
            let target_fq = format!("{}.{name}", self.expand_alias(&su.target));
            if let Some(found) = self.lookup_repo_decl(&target_fq) {
                return found;
            }
        }
        if let [only] = self.file.invocations.static_usings.as_slice() {
            let target_fq = format!("{}.{name}", self.expand_alias(&only.target));
            return split_external_target(&target_fq);
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_member(
        &self,
        inv: &CSharpInvocation,
        chain: &[String],
        created: Option<&str>,
        is_this: bool,
        member: &str,
    ) -> TargetPair {
        let owner_type = if is_this && chain.is_empty() {
            inv.owner_type.clone()
        } else if let Some(ty) = created {
            Some(ty.to_string())
        } else if let [ident] = chain {
            if let Some(local) =
                lookup_local(&self.file.invocations, inv.block_id, ident, inv.start_byte)
            {
                match &local.kind {
                    CSharpLocalKind::Value { type_name } => type_name.clone(),
                    CSharpLocalKind::LocalFn { .. } => None,
                }
            } else {
                Some(self.expand_alias(ident))
            }
        } else if !chain.is_empty() {
            Some(self.expand_alias(&chain.join(".")))
        } else {
            None
        };
        let Some(owner) = owner_type else {
            return (ResolvedCallTarget::Unknown, None);
        };
        let resolved_type = self.resolve_type_fq(inv, &owner);
        let fq_member = format!("{resolved_type}.{member}");
        if let Some(found) = self.lookup_repo_decl(&fq_member) {
            return found;
        }
        if resolved_type.contains('.') {
            return split_external_target(&fq_member);
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_construct(&self, inv: &CSharpInvocation, type_name: &str) -> TargetPair {
        let fq = self.resolve_type_fq(inv, &self.expand_alias(type_name));
        if let Some(found) = self.lookup_repo_decl(&format!("{fq}..ctor")) {
            return found;
        }
        if let Some(files) = self.types_by_fq.get(&fq) {
            let visible: Vec<&PathBuf> = files.iter().filter(|f| self.is_visible(f)).collect();
            if let [only] = visible.as_slice() {
                return self.repo_target(only, &fq);
            }
        }
        if fq.contains('.') {
            return split_external_target(&fq);
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn expand_alias(&self, name: &str) -> String {
        let (head, rest) = name
            .split_once('.')
            .map_or((name, None), |(h, r)| (h, Some(r)));
        if let Some(alias) = self
            .file
            .invocations
            .using_aliases
            .iter()
            .find(|a| a.alias == head)
        {
            return rest.map_or_else(
                || alias.target.clone(),
                |tail| format!("{}.{tail}", alias.target),
            );
        }
        name.to_string()
    }

    fn resolve_type_fq(&self, inv: &CSharpInvocation, raw: &str) -> String {
        let expanded = self.expand_alias(raw);
        if expanded.contains('.') {
            return expanded;
        }
        if let Some(ns) = &inv.namespace {
            let same_ns = format!("{ns}.{expanded}");
            if self.types_by_fq.contains_key(&same_ns) {
                return same_ns;
            }
        }
        let mut matches: Vec<String> = self
            .file
            .usings
            .iter()
            .chain(&self.file.global_usings)
            .map(|u| format!("{u}.{expanded}"))
            .filter(|c| {
                self.types_by_fq
                    .get(c)
                    .is_some_and(|fs| fs.iter().any(|f| self.is_visible(f)))
            })
            .collect();
        matches.sort();
        matches.dedup();
        if let [only] = matches.as_slice() {
            return only.clone();
        }
        if matches.is_empty() && self.file.usings.len() == 1 {
            return format!("{}.{expanded}", self.file.usings[0]);
        }
        expanded
    }
}
