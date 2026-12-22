use syn::{ext::IdentExt, spanned::Spanned, visit::Visit, ExprCall, ExprMethodCall};

mod ordering;
mod siblings;
mod statements;
pub use ordering::ordering_statements;
pub use siblings::{siblings, Sibling};
pub use statements::{block_opens, statements};

/// A function or method call in a Rust file, for configured lock helpers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RustCallSite {
    /// Path segments joined by `.`, or only the method name for a method call.
    pub callee: String,
    pub line: u32,
    /// Byte offset of the callee (the method name for a method call).
    pub offset: u32,
    pub arg_count: u32,
}

/// Lexical facts from one Rust parse, beside the executor calls.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RustSourceFacts {
    pub function_scope_changes: Vec<(u32, Option<u32>)>,
    pub call_sites: Vec<RustCallSite>,
    /// Byte offsets of `;` tokens, which end the statements that own a comment.
    pub semicolons: Vec<u32>,
    /// Statement byte ranges (start, end before its `;`), sorted by start.
    pub statements: Vec<(u32, u32)>,
    /// Control-flow-aware statement and body ranges for ordering rules.
    pub ordering_statements: Vec<crate::lock_reason::OrderingStatement>,
    /// Offsets of nested block `{`, sorted; see `block_opens`.
    pub block_opens: Vec<u32>,
    /// Non-last sibling expressions; see `siblings`.
    pub siblings: Vec<Sibling>,
}

/// Direct and method calls outside macro bodies, in source order.
pub fn call_sites(file: &syn::File) -> Vec<RustCallSite> {
    let mut collector = Collector::default();
    collector.visit_file(file);
    collector.sites.sort_by_key(|site| site.offset);
    collector.sites
}

#[derive(Default)]
struct Collector {
    sites: Vec<RustCallSite>,
}

impl Collector {
    fn record(&mut self, callee: String, site: proc_macro2::Span, arg_count: usize) {
        self.sites.push(RustCallSite {
            callee,
            line: site.start().line as u32,
            offset: site.byte_range().start as u32,
            arg_count: arg_count as u32,
        });
    }
}

impl<'ast> Visit<'ast> for Collector {
    fn visit_expr_call(&mut self, call: &'ast ExprCall) {
        if let Some(path) = super::callee::path(&call.func) {
            let callee = path
                .segments
                .iter()
                .map(|segment| segment.ident.unraw().to_string())
                .collect::<Vec<_>>()
                .join(".");
            self.record(callee, call.func.span(), call.args.len());
        }
        syn::visit::visit_expr_call(self, call);
    }

    fn visit_expr_method_call(&mut self, call: &'ast ExprMethodCall) {
        self.record(
            call.method.unraw().to_string(),
            call.method.span(),
            call.args.len(),
        );
        syn::visit::visit_expr_method_call(self, call);
    }
}

#[cfg(test)]
mod tests;

/// Function boundaries for executor waivers, including expression closures
/// with no block or statement of their own.
pub fn function_scope_changes(file: &syn::File) -> Vec<(u32, Option<u32>)> {
    let mut scopes = FunctionScopes::default();
    scopes.visit_file(file);
    scopes.changes
}

#[derive(Default)]
struct FunctionScopes {
    current: Option<u32>,
    changes: Vec<(u32, Option<u32>)>,
}

impl FunctionScopes {
    fn within(&mut self, node: &impl Spanned, visit: impl FnOnce(&mut Self)) {
        let span = node.span().byte_range();
        let outer = self.current.replace(span.start as u32);
        self.changes.push((span.start as u32, self.current));
        visit(self);
        self.current = outer;
        self.changes.push((span.end as u32, outer));
    }
}

impl<'ast> Visit<'ast> for FunctionScopes {
    fn visit_expr_closure(&mut self, node: &'ast syn::ExprClosure) {
        self.within(node, |this| syn::visit::visit_expr_closure(this, node));
    }

    fn visit_item_fn(&mut self, node: &'ast syn::ItemFn) {
        self.within(node, |this| syn::visit::visit_item_fn(this, node));
    }

    fn visit_impl_item_fn(&mut self, node: &'ast syn::ImplItemFn) {
        self.within(node, |this| syn::visit::visit_impl_item_fn(this, node));
    }

    fn visit_trait_item_fn(&mut self, node: &'ast syn::TraitItemFn) {
        self.within(node, |this| syn::visit::visit_trait_item_fn(this, node));
    }
}
