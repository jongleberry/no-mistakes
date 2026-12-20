use std::collections::BTreeSet;
use syn::visit::Visit;
// Destructuring assignments can write several places at once.
pub(super) struct Targets<'a>(pub(super) &'a mut BTreeSet<String>);

impl Visit<'_> for Targets<'_> {
    fn visit_expr_index(&mut self, index: &syn::ExprIndex) {
        // Only the indexed collection is written. The index expression is a read.
        self.visit_expr(&index.expr);
    }

    fn visit_expr_path(&mut self, path: &syn::ExprPath) {
        if let Some(ident) = path.path.get_ident() {
            self.0.insert(ident.to_string());
        }
    }
}
