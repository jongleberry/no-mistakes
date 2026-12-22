mod apply;
#[cfg(test)]
mod binding_identity_tests;
mod builder;
mod compound;
mod control;
mod deferred;
mod escape;
mod helper_evaluate;
mod helpers;
mod index;
mod input_type;
mod join;
mod loops;
mod mutations;
mod origin;
mod place;
mod prove;
mod scope;
mod targets;
#[cfg(test)]
mod tests;
mod text;
mod text_mutation;
mod visit;

use crate::prepared::rust_sql::bindings::Bindings;
use crate::EmbeddedSqlCall;
use scope::Handle;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::visit::Visit;
use syn::{Block, Expr, FnArg, Local, Signature};

pub(super) fn attach<'a>(
    file: &syn::File,
    calls: &'a mut Vec<EmbeddedSqlCall>,
) -> index::Executions<'a> {
    let mut flow = Flow {
        bindings: Bindings::collect(&file.items),
        locals: Vec::new(),
        scopes: vec![BTreeMap::new()],
        calls: index::Executions::new(calls),
        helpers: helpers::collect(&file.items),
        allowed: Default::default(),
        function: 0,
        in_fn: false,
        depth: 0,
        probing: false,
        discarded: false,
        dead: false,
        may_exit: false,
        returns: None,
    };
    flow.visit_file(file);
    flow.calls
}

struct Flow<'a> {
    bindings: Bindings,
    locals: Vec<Bindings>,
    scopes: Vec<BTreeMap<String, Handle>>,
    calls: index::Executions<'a>,
    helpers: BTreeMap<String, helpers::Returned>,
    allowed: crate::fx::FxHashSet<usize>,
    function: u32,
    in_fn: bool,
    depth: u32,
    probing: bool,
    discarded: bool,
    dead: bool,
    /// A path to this point can leave the function before a later write runs.
    may_exit: bool,
    returns: Option<BodyReturns>,
}

// Returning paths skip the rest of this body but still reach its caller.
// Keep only bindings visible at entry, excluding arm and block locals.
struct BodyReturns {
    depth: usize,
    scopes: Option<Vec<BTreeMap<String, Handle>>>,
}

impl BodyReturns {
    fn record(&mut self, scopes: &[BTreeMap<String, Handle>]) {
        let outer = &scopes[..self.depth];
        self.scopes = Some(match &self.scopes {
            Some(previous) => join::stacks(previous, outer),
            None => outer.to_vec(),
        });
    }
}

impl Flow<'_> {
    fn run_body(&mut self, visit: impl FnOnce(&mut Self)) {
        let saved = (self.dead, self.may_exit);
        let parent = self.returns.replace(BodyReturns {
            depth: self.scopes.len(),
            scopes: None,
        });
        self.nested(visit);
        if let Some(returned) =
            std::mem::replace(&mut self.returns, parent).and_then(|body| body.scopes)
        {
            self.scopes = if self.dead {
                returned
            } else {
                join::stacks(&returned, &self.scopes)
            };
        }
        (self.dead, self.may_exit) = saved;
    }

    fn enter(&mut self, signature: &Signature, block: &Block, allow_helper_tail: bool) {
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

    fn bind_local(&mut self, local: &Local) {
        let Some(name) = scope::pat_ident(&local.pat) else {
            return;
        };
        let handle = local
            .init
            .as_ref()
            .map(|init| self.classified(&init.expr))
            .unwrap_or(Handle::Value {
                id: origin::byte_start(&local.pat),
            });
        if let Some(init) = &local.init {
            if let Some(source) = scope::moved_name(&init.expr) {
                if matches!(handle, Handle::Transaction { .. }) {
                    scope::close_name(&mut self.scopes, &source);
                }
            }
        }
        scope::insert(&mut self.scopes, &name.unraw().to_string(), handle);
    }

    fn classified(&self, expr: &Expr) -> Handle {
        scope::classify(
            &self.scopes,
            &self.bindings,
            &self.locals,
            &self.helpers,
            expr,
        )
    }

    fn nested(&mut self, visit: impl FnOnce(&mut Self)) {
        self.depth += 1;
        visit(self);
        self.depth -= 1;
    }
}
