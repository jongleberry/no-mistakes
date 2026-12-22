mod apply;
#[cfg(test)]
mod binding_identity_tests;
mod body_returns;
mod builder;
mod compound;
mod control;
mod deferred;
mod enter;
mod escape;
mod helper_chain;
mod helper_evaluate;
mod helper_text;
mod helpers;
mod index;
mod input_type;
mod join;
mod join_handles;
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
use body_returns::BodyReturns;
use scope::Handle;
use std::collections::BTreeMap;
use syn::ext::IdentExt;
use syn::visit::Visit;
use syn::{Expr, Local};

pub(super) fn attach<'a>(
    file: &syn::File,
    calls: &'a mut Vec<EmbeddedSqlCall>,
    record_executions: bool,
) -> index::Executions<'a> {
    let mut executions = index::Executions::new(calls);
    executions.record = record_executions;
    let mut flow = Flow {
        bindings: Bindings::collect(&file.items),
        locals: Vec::new(),
        scopes: vec![BTreeMap::new()],
        calls: executions,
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

    fn bind_local(&mut self, local: &Local) {
        let Some(name) = scope::pat_ident(&local.pat) else {
            scope::bind_pattern(&mut self.scopes, &local.pat);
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
