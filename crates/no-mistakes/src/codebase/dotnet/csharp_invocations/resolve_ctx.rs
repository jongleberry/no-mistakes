use super::resolve::FileResolveCtx;
use super::resolve_helpers::{
    lookup_local, lookup_member_local, namespace_visible, split_external_target, RepoDeclLookup,
    TargetPair,
};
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
            CSharpCallKind::Unknown => (ResolvedCallTarget::Unknown, None),
        }
    }

    fn resolve_bare(&self, inv: &CSharpInvocation, name: &str) -> TargetPair {
        let invs = &self.file.invocations;
        if let Some(local) = lookup_local(invs, self.locals_index, inv.block_id, name, inv.start_byte) {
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
            match self.lookup_repo_decl(&fq, inv.type_arity) {
                RepoDeclLookup::Found(found) => return found,
                RepoDeclLookup::Ambiguous => return (ResolvedCallTarget::Unknown, None),
                RepoDeclLookup::NotFound => {}
            }
        }
        let call_ns = inv.namespace.as_deref();
        let visible_statics: Vec<_> = invs
            .static_usings
            .iter()
            .filter(|su| namespace_visible(su.enclosing_namespace.as_deref(), su.is_global, call_ns))
            .collect();
        for su in &visible_statics {
            let target_fq = format!("{}.{name}", self.expand_alias(call_ns, &su.target));
            match self.lookup_repo_decl(&target_fq, inv.type_arity) {
                RepoDeclLookup::Found(found) => return found,
                RepoDeclLookup::Ambiguous => return (ResolvedCallTarget::Unknown, None),
                RepoDeclLookup::NotFound => {}
            }
        }
        if let [only] = visible_statics.as_slice() {
            let target_fq = format!("{}.{name}", self.expand_alias(call_ns, &only.target));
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
        let invs = &self.file.invocations;
        let call_ns = inv.namespace.as_deref();
        let owner_type = if is_this && chain.is_empty() {
            inv.owner_type.clone()
        } else if is_this {
            match chain {
                [field] => lookup_member_local(invs, self.locals_index, inv.block_id, field)
                    .and_then(|b| match &b.kind {
                        CSharpLocalKind::Value { type_name } => type_name.clone(),
                        CSharpLocalKind::LocalFn { .. } => None,
                    }),
                _ => None,
            }
        } else if let Some(ty) = created {
            Some(ty.to_string())
        } else if let [ident] = chain {
            if let Some(local) = lookup_local(invs, self.locals_index, inv.block_id, ident, inv.start_byte) {
                match &local.kind {
                    CSharpLocalKind::Value { type_name } => type_name.clone(),
                    CSharpLocalKind::LocalFn { .. } => None,
                }
            } else {
                Some(self.expand_alias(call_ns, ident))
            }
        } else if let Some(head) = chain.first() {
            if lookup_local(invs, self.locals_index, inv.block_id, head, inv.start_byte).is_some() {
                None
            } else {
                Some(self.expand_alias(call_ns, &chain.join(".")))
            }
        } else {
            None
        };
        let Some(owner) = owner_type else {
            return (ResolvedCallTarget::Unknown, None);
        };
        let resolved_type = self.resolve_type_fq(inv, &owner);
        let fq_member = format!("{resolved_type}.{member}");
        match self.lookup_repo_decl(&fq_member, inv.type_arity) {
            RepoDeclLookup::Found(found) => return found,
            RepoDeclLookup::Ambiguous => return (ResolvedCallTarget::Unknown, None),
            RepoDeclLookup::NotFound => {}
        }
        if resolved_type.contains('.') {
            return split_external_target(&fq_member);
        }
        (ResolvedCallTarget::Unknown, None)
    }

    fn resolve_construct(&self, inv: &CSharpInvocation, type_name: &str) -> TargetPair {
        let fq = self.resolve_type_fq(inv, &self.expand_alias(inv.namespace.as_deref(), type_name));
        match self.lookup_repo_decl(&format!("{fq}..ctor"), 0) {
            RepoDeclLookup::Found(found) => return found,
            RepoDeclLookup::Ambiguous => return (ResolvedCallTarget::Unknown, None),
            RepoDeclLookup::NotFound => {}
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

    fn expand_alias(&self, call_ns: Option<&str>, name: &str) -> String {
        let (head, rest) = name.split_once('.').map_or((name, None), |(h, r)| (h, Some(r)));
        let best = self
            .file
            .invocations
            .using_aliases
            .iter()
            .filter(|a| a.alias == head && namespace_visible(a.enclosing_namespace.as_deref(), a.is_global, call_ns))
            .max_by_key(|a| (usize::from(!a.is_global), a.enclosing_namespace.as_ref().map_or(0, String::len)));
        if let Some(alias) = best {
            return rest.map_or_else(|| alias.target.clone(), |tail| format!("{}.{tail}", alias.target));
        }
        name.to_string()
    }

    fn resolve_type_fq(&self, inv: &CSharpInvocation, raw: &str) -> String {
        let call_ns = inv.namespace.as_deref();
        let expanded = self.expand_alias(call_ns, raw);
        if expanded.contains('.') {
            return expanded;
        }
        if let Some(ns) = &inv.namespace {
            let same_ns = format!("{ns}.{expanded}");
            if self.types_by_fq.contains_key(&same_ns) {
                return same_ns;
            }
        }
        let visible_usings: Vec<&str> = self
            .file
            .invocations
            .namespace_usings
            .iter()
            .filter(|u| namespace_visible(u.enclosing_namespace.as_deref(), u.is_global, call_ns))
            .map(|u| u.namespace.as_str())
            .chain(self.file.global_usings.iter().map(String::as_str))
            .collect();
        let mut matches: Vec<String> = visible_usings
            .iter()
            .map(|u| format!("{u}.{expanded}"))
            .filter(|c| self.types_by_fq.get(c).is_some_and(|fs| fs.iter().any(|f| self.is_visible(f))))
            .collect();
        matches.sort();
        matches.dedup();
        if let [only] = matches.as_slice() {
            return only.clone();
        }
        if matches.is_empty() && visible_usings.len() == 1 {
            return format!("{}.{expanded}", visible_usings[0]);
        }
        expanded
    }
}
