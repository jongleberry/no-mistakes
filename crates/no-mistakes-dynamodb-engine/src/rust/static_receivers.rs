//! Receivers reached through a static or a same-file accessor function.

use super::items::{Access, Res};
use super::RustCollector;
use syn::{visit::Visit, Expr, Pat, UnOp};

/// A method name and its argument count.
type Step = (String, usize);

impl RustCollector<'_> {
    pub(super) fn is_dynamo_client_receiver(&self, expr: &Expr) -> bool {
        self.is_bound_client(expr) || self.is_static_client(expr, &[])
    }

    /// Enter a block, whose items are visible throughout it.
    pub(super) fn push_item_scopes(&mut self, block: &syn::Block) {
        self.push_block_scopes();
        if let Some(scope) = self.block_item_scopes.last_mut() {
            *scope = super::items::ItemScope::from_block(block);
        }
    }

    /// An inline module sees none of the enclosing blocks.
    pub(super) fn walk_module(&mut self, node: &syn::ItemMod) {
        self.mod_stack.push(node.ident.to_string());
        let uses = std::mem::take(&mut self.block_use_scopes);
        let items = std::mem::take(&mut self.block_item_scopes);
        syn::visit::visit_item_mod(self, node);
        self.block_item_scopes = items;
        self.block_use_scopes = uses;
        self.mod_stack.pop();
    }

    /// A default method's parameters can hide a same-file accessor.
    pub(super) fn walk_trait_fn(&mut self, node: &syn::TraitItemFn) {
        self.push_block_scopes();
        for input in &node.sig.inputs {
            if let syn::FnArg::Typed(typed) = input {
                self.shadow_pat(&typed.pat);
            }
        }
        if let Some(block) = &node.default {
            self.visit_block(block);
        }
        self.pop_block_scopes();
    }

    /// Whether `root` followed by `chain` is exactly a way to reach the client.
    pub(super) fn is_static_client(
        &self,
        root: &Expr,
        chain: &[super::builder::ChainStep<'_>],
    ) -> bool {
        let mut steps: Vec<Step> = Vec::new();
        let mut base = root;
        loop {
            base = match base {
                Expr::Paren(e) => &e.expr,
                Expr::Group(e) => &e.expr,
                Expr::Reference(e) => &e.expr,
                Expr::Unary(e) if matches!(e.op, UnOp::Deref(_)) => &e.expr,
                Expr::Await(e) => &e.base,
                Expr::MethodCall(call) => {
                    steps.insert(0, (call.method.to_string(), call.args.len()));
                    &call.receiver
                }
                _ => break,
            };
        }
        steps.extend(chain.iter().map(|(m, args, _)| (m.to_string(), args.len())));
        let (found, rest) = match base {
            Expr::Path(_) => match self.named_item(base) {
                Some(Res::Static(Access::Direct)) => (true, steps.as_slice()),
                Some(Res::Static(Access::Once)) => match filled(&steps) {
                    Some(rest) => (true, rest),
                    None => return false,
                },
                _ => return false,
            },
            Expr::Call(call) => {
                let found = self.named_item(&call.func);
                (
                    matches!(found, Some(Res::Function { accessor: true, .. })),
                    &steps[..],
                )
            }
            _ => return false,
        };
        found && rest.iter().all(|(m, args)| m == "clone" && *args == 0)
    }

    /// Whether the callee can only be a function whose own call was recorded.
    /// A configured wrapper forwards what it is given, so it never is.
    pub(super) fn calls_judged_fn(&self, name: &str, callee: &Expr) -> bool {
        !self.custom_wrappers.contains(name)
            && matches!(
                self.named_item(callee),
                Some(Res::Function { id: Some(id), .. }) if self.judged_fns.contains(&id)
            )
    }

    /// The same-file item a path expression names, unless a local hides it.
    fn named_item(&self, expr: &Expr) -> Option<Res> {
        let Expr::Path(path) = expr else {
            return None;
        };
        if path.qself.is_some() || path.path.leading_colon.is_some() {
            return None;
        }
        let segments: Vec<String> = path
            .path
            .segments
            .iter()
            .map(|s| s.ident.to_string())
            .collect();
        if let [name] = segments.as_slice() {
            if self.client_var_scopes.iter().any(|s| s.contains_key(name)) {
                return None;
            }
        }
        self.client_ctx
            .items
            .resolve(&segments, &self.mod_stack, &self.block_item_scopes)
    }

    /// `if let Some(client) = CELL.get()` binds the client.
    pub(super) fn bind_filled_cell(&mut self, pat: &Pat, scrutinee: &Expr) {
        let Pat::TupleStruct(some) = pat else {
            return;
        };
        let (true, Some(Pat::Ident(bound))) = (some.path.is_ident("Some"), some.elems.first())
        else {
            return;
        };
        let Expr::MethodCall(get) = scrutinee else {
            return;
        };
        let mut cell = &*get.receiver;
        while let Expr::Reference(syn::ExprReference { expr, .. })
        | Expr::Paren(syn::ExprParen { expr, .. }) = cell
        {
            cell = expr;
        }
        if some.elems.len() == 1
            && get.method == "get"
            && get.args.is_empty()
            && self.named_item(cell) == Some(Res::Static(Access::Once))
        {
            self.bind_client_var(bound.ident.to_string(), true);
        }
    }

    /// Names bound by `let` inside an `a && let .. = ..` chain.
    pub(super) fn shadow_chain(&mut self, condition: &Expr) {
        match condition {
            Expr::Let(binding) => self.shadow_pat(&binding.pat),
            Expr::Binary(chain) => {
                self.shadow_chain(&chain.left);
                self.shadow_chain(&chain.right);
            }
            _ => {}
        }
    }
}

/// The steps left after a cell has handed out its value.
fn filled(steps: &[Step]) -> Option<&[Step]> {
    let step = |i: usize| steps.get(i).map(|(m, args)| (m.as_str(), *args));
    match (step(0), step(1)) {
        (Some(("get_or_init", 1)), _) => Some(&steps[1..]),
        (Some(("get", 0)), Some(("unwrap", 0) | ("expect", 1))) => Some(&steps[2..]),
        _ => None,
    }
}
