use super::scope::Handle;
use super::{helpers, input_type, origin, scope, Flow};
use crate::prepared::rust_sql::bindings::Bindings;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, FnArg, Signature};

impl Flow<'_> {
    pub(super) fn enter(&mut self, signature: &Signature, block: &Block, allow_helper_tail: bool) {
        let saved = (
            self.function,
            self.in_fn,
            self.dead,
            self.may_exit,
            self.discarded,
        );
        let allowed = std::mem::take(&mut self.allowed);
        let returns = self.returns.take();
        (self.function, self.in_fn) = (origin::byte_start(&signature.ident), true);
        (self.dead, self.may_exit, self.discarded) = (false, false, false);
        if allow_helper_tail
            && self
                .helpers
                .get(&signature.ident.unraw().to_string())
                .is_some_and(|returned| !returned.escaped)
        {
            if let Some(tail) = helpers::tail_expr(block) {
                origin::allow_chain(&mut self.allowed, tail);
            }
        }
        self.locals.push(Bindings::function(signature, block));
        self.scopes.push(BTreeMap::new());
        self.bind_params(signature);
        self.visit_block(block);
        self.scopes.pop();
        self.locals.pop();
        self.returns = returns;
        self.allowed = allowed;
        (
            self.function,
            self.in_fn,
            self.dead,
            self.may_exit,
            self.discarded,
        ) = saved;
    }

    fn bind_params(&mut self, signature: &Signature) {
        let mut index = 0usize;
        for input in &signature.inputs {
            let FnArg::Typed(pat) = input else { continue };
            let parameter = index;
            index += 1;
            let Some(name) = scope::pat_ident(&pat.pat) else {
                continue;
            };
            let id = origin::byte_start(&pat.pat);
            let handle = match scope::type_handle(
                &self.bindings,
                &self.locals,
                &pat.ty,
                id,
                pat.pat.span().start().line as u32,
            ) {
                Handle::Value { id } => Handle::Input {
                    id,
                    index: parameter,
                    name: name.unraw().to_string(),
                    ty: input_type::input_type(&pat.ty),
                },
                other => other,
            };
            scope::insert(&mut self.scopes, &name.unraw().to_string(), handle);
        }
    }
}
