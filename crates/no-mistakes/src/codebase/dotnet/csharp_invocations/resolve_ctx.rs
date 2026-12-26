use super::resolve::FileResolveCtx;
use super::resolve_helpers::{
    lookup_local, lookup_member_local, namespace_visible, split_external_target, RepoDeclLookup,
    TargetPair,
};
use super::types::{CSharpCallKind, CSharpInvocation, CSharpLocalKind};
type Resolution = Result<TargetPair, &'static str>;

impl FileResolveCtx<'_> {
    pub(super) fn binding_type(&self, inv: &CSharpInvocation, name: &str) -> Option<&str> {
        let local = lookup_local(
            &self.file.invocations,
            self.locals_index,
            inv.block_id,
            name,
            inv.start_byte,
        )?;
        match &local.kind {
            CSharpLocalKind::Value { type_name } => type_name.as_deref(),
            CSharpLocalKind::LocalFn { .. } => None,
        }
    }

    pub(super) fn resolve(&self, inv: &CSharpInvocation) -> Resolution {
        if inv
            .arguments
            .iter()
            .any(|arg| self.argument_type(inv, arg) == Some("dynamic"))
        {
            return Err("dynamic argument requires runtime overload resolution");
        }
        match &inv.kind {
            CSharpCallKind::Conditional => Err("call depends on build symbols"),
            CSharpCallKind::Base { owner, member } => {
                self.resolve_member(inv, &[], Some(owner), false, member)
            }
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
            CSharpCallKind::Assign { name } => {
                let ty = self
                    .binding_type(inv, name)
                    .ok_or("unknown assignment type")?;
                self.resolve_construct(inv, ty)
            }
            CSharpCallKind::Construct { type_name } => self.resolve_construct(inv, type_name),
            CSharpCallKind::Unknown => Err("no unique declaration in scope"),
        }
    }

    fn resolve_bare(&self, inv: &CSharpInvocation, name: &str) -> Resolution {
        let invs = &self.file.invocations;
        if let Some(local) =
            lookup_local(invs, self.locals_index, inv.block_id, name, inv.start_byte)
        {
            return match &local.kind {
                CSharpLocalKind::LocalFn { canonical_scope } => {
                    Ok(self.repo_target(&self.file.path, canonical_scope))
                }
                CSharpLocalKind::Value { .. } => Err("delegate target depends on a runtime value"),
            };
        }
        if let Some(owner) = &inv.owner_type {
            let fq = inv.namespace.as_ref().map_or_else(
                || format!("{owner}.{name}"),
                |ns| format!("{ns}.{owner}.{name}"),
            );
            match self.lookup_repo_decl(&fq, inv) {
                RepoDeclLookup::Found(found) => return Ok(found),
                RepoDeclLookup::Unknown(reason) => return Err(reason),
                RepoDeclLookup::NotFound => {}
            }
        }
        let call_ns = inv.namespace.as_deref();
        let visible_statics = invs.static_usings.iter().filter(|su| {
            namespace_visible(su.enclosing_namespace.as_deref(), su.is_global, call_ns)
        });
        let mut static_targets: Vec<String> = Vec::new();
        for su in visible_statics {
            if su.conditional {
                return Err("static import depends on build symbols");
            }
            let Some(expanded) = self.expand_alias(call_ns, &su.target) else {
                return Err("no unique declaration in scope");
            };
            let target_fq = format!("{expanded}.{name}");
            if !static_targets.contains(&target_fq) {
                static_targets.push(target_fq);
            }
        }
        let mut matched: Vec<TargetPair> = Vec::new();
        for target_fq in &static_targets {
            match self.lookup_repo_decl(target_fq, inv) {
                RepoDeclLookup::Found(found) => matched.push(found),
                RepoDeclLookup::Unknown(reason) => return Err(reason),
                RepoDeclLookup::NotFound => {}
            }
        }
        match matched.as_slice() {
            [only] => return Ok(only.clone()),
            [] => {
                if let [only_fq] = static_targets.as_slice() {
                    return Ok(split_external_target(only_fq));
                }
            }
            _ => return Err("no unique declaration in scope"),
        }
        Err("no unique declaration in scope")
    }

    fn resolve_member(
        &self,
        inv: &CSharpInvocation,
        chain: &[String],
        created: Option<&str>,
        is_this: bool,
        member: &str,
    ) -> Resolution {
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
            if let Some(local) =
                lookup_local(invs, self.locals_index, inv.block_id, ident, inv.start_byte)
            {
                match &local.kind {
                    CSharpLocalKind::Value { type_name } => type_name.clone(),
                    CSharpLocalKind::LocalFn { .. } => None,
                }
            } else {
                self.expand_alias(call_ns, ident)
            }
        } else if let Some(head) = chain.first() {
            if lookup_local(invs, self.locals_index, inv.block_id, head, inv.start_byte).is_some() {
                None
            } else {
                self.expand_alias(call_ns, &chain.join("."))
            }
        } else {
            None
        };
        let Some(owner) = owner_type else {
            return Err("no unique declaration in scope");
        };
        if owner == "dynamic" {
            return Err("dynamic receiver requires runtime dispatch");
        }
        let Some(resolved_type) = self.resolve_type_fq(inv, &owner) else {
            return Err("no unique declaration in scope");
        };
        let fq_member = format!("{resolved_type}.{member}");
        match self.lookup_repo_decl(&fq_member, inv) {
            RepoDeclLookup::Found(found) => return Ok(found),
            RepoDeclLookup::Unknown(reason) => return Err(reason),
            RepoDeclLookup::NotFound => {}
        }
        if member == "Invoke"
            && matches!(
                resolved_type.split('<').next().unwrap_or_default(),
                "System.Action"
                    | "System.Func"
                    | "System.Predicate"
                    | "System.Converter"
                    | "System.Comparison"
            )
        {
            return Err("delegate target depends on a runtime value");
        }
        if self.visible_type(&resolved_type) {
            return Err("no unique declaration in scope");
        }
        if resolved_type.contains('.') {
            return Ok(split_external_target(&fq_member));
        }
        Err("no unique declaration in scope")
    }
}
