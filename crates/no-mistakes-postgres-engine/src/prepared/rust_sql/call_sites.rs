use syn::{ext::IdentExt, spanned::Spanned, visit::Visit, ExprCall, ExprMethodCall};

mod siblings;
mod statements;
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
    pub call_sites: Vec<RustCallSite>,
    /// Byte offsets of `;` tokens, which end the statements that own a comment.
    pub semicolons: Vec<u32>,
    /// Statement byte ranges (start, end before its `;`), sorted by start.
    pub statements: Vec<(u32, u32)>,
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
