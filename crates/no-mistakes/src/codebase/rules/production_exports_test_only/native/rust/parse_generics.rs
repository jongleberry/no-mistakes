use super::parse::RustItemBinding;
use super::parse_attrs::{has_cfg_test, has_non_test_cfg};
use super::parse_bindings::RustNs;
use super::parse_refs::RefVisitor;
use syn::visit::Visit;

impl RefVisitor<'_> {
    // An item parameter hides outer types even in its signature. Keep the body
    // one level deeper so an inner import can still introduce a nearer module.
    pub(super) fn with_type_params(
        &mut self,
        generics: &syn::Generics,
        visit: impl FnOnce(&mut Self),
    ) {
        if generics.type_params().next().is_none() {
            return visit(self);
        }
        self.next_scope += 1;
        self.scope.push(self.next_scope);
        for param in generics.type_params() {
            self.out.item_bindings.push(RustItemBinding {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name: param.ident.to_string(),
                in_cfg_test: self.in_cfg_test || has_cfg_test(&param.attrs),
                // Only a gate on the parameter can remove it while leaving the body.
                is_cfg_gated: has_non_test_cfg(&param.attrs),
                ns: RustNs::TYPE,
                is_pat_value: false,
            });
        }
        visit(self);
        self.scope.pop();
    }

    pub(super) fn visit_impl_body(&mut self, node: &syn::ItemImpl) {
        self.visit_generics(&node.generics);
        if let Some((path, _)) = &node.trait_ {
            self.visit_type_positioned_path(path);
        }
        self.visit_type(&node.self_ty);
        for item in &node.items {
            self.visit_impl_item(item);
        }
    }
}
