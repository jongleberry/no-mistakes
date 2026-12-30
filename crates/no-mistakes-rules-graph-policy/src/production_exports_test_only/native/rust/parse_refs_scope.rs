use super::parse::{RustIdentRef, RustItemBinding, RustPathRef};
use super::parse_attrs::{has_cfg_test, has_non_test_cfg, is_test_item, item_has_non_test_cfg};
use super::parse_bindings::{
    collect_fn_arg_bindings, collect_pat_bindings, item_binding_names, item_is_test,
    lookup_local_shadow, LocalShadow, RustNs,
};
use super::parse_cfg::declaration_has_non_test_cfg;
use super::parse_refs::RefVisitor;
use syn::visit::Visit;
use syn::{Attribute, Block, Path, Signature, Type};

impl RefVisitor<'_> {
    pub(super) fn record_path(&mut self, node: &Path, ns: Option<RustNs>, check_locals: bool) {
        let segs: Vec<String> = node.segments.iter().map(|s| s.ident.to_string()).collect();
        if segs.len() >= 2 {
            self.out.path_refs.push(RustPathRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                segments: segs,
                in_cfg_test: self.in_cfg_test,
            });
        } else if let [ident] = segs.as_slice() {
            let local_shadow = if check_locals && ns != Some(RustNs::TYPE) {
                lookup_local_shadow(&self.locals, ident)
            } else {
                LocalShadow::None
            };
            self.out.ident_refs.push(RustIdentRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name: ident.clone(),
                in_cfg_test: self.in_cfg_test,
                local_shadow,
                ns,
                is_pat_ident: false,
            });
        }
    }

    pub(super) fn visit_type_positioned_path(&mut self, path: &Path) {
        self.record_path(path, Some(RustNs::TYPE), false);
        for seg in &path.segments {
            self.visit_path_arguments(&seg.arguments);
        }
    }

    /// A bare single-segment path in `GenericArgument::Type` or `AssocType` (e.g. `Ring<BUF_SIZE>`,
    /// `Trait<N = BUF_SIZE>`) can be a type or a const in syn 3; resolve it in both namespaces.
    pub(super) fn visit_generic_type_or_const(&mut self, ty: &Type) {
        if let Type::Path(tp) = ty {
            if tp.qself.is_none() && tp.path.segments.len() == 1 {
                self.record_path(&tp.path, None, false);
                for seg in &tp.path.segments {
                    self.visit_path_arguments(&seg.arguments);
                }
                return;
            }
        }
        self.visit_type(ty);
    }

    /// Const expressions (`[u8; N]`, `[0; N]`, `const { N }`, range bounds) cannot capture locals.
    pub(super) fn visit_without_locals(&mut self, f: impl FnOnce(&mut Self)) {
        let saved = std::mem::take(&mut self.locals);
        f(self);
        self.locals = saved;
    }

    pub(super) fn visit_generic_arg(&mut self, node: &syn::GenericArgument) {
        match node {
            syn::GenericArgument::Type(ty) => self.visit_generic_type_or_const(ty),
            syn::GenericArgument::AssocType(at) => {
                if let Some(g) = &at.generics {
                    self.visit_angle_bracketed_generic_arguments(g);
                }
                self.visit_generic_type_or_const(&at.ty);
            }
            syn::GenericArgument::Const(expr) => {
                self.visit_without_locals(|this| this.visit_expr(expr));
            }
            syn::GenericArgument::AssocConst(ac) => {
                self.visit_without_locals(|this| syn::visit::visit_assoc_const(this, ac));
            }
            _ => syn::visit::visit_generic_argument(self, node),
        }
    }

    pub(super) fn record_plain_pat_ident(&mut self, node: &syn::PatIdent) {
        if super::parse_bindings::is_plain_pat_ident(node) {
            self.out.ident_refs.push(RustIdentRef {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name: node.ident.to_string(),
                in_cfg_test: self.in_cfg_test,
                local_shadow: LocalShadow::None,
                ns: Some(RustNs::VALUE),
                is_pat_ident: true,
            });
        }
    }

    pub(super) fn visit_with_pat(&mut self, pat: &syn::Pat, f: impl FnOnce(&mut Self)) {
        self.visit_pat(pat);
        let mut bindings = Vec::new();
        collect_pat_bindings(pat, &mut bindings);
        self.locals.push(bindings);
        f(self);
        self.locals.pop();
    }

    pub(super) fn visit_fn_like<'ast>(
        &mut self,
        attrs: &'ast [Attribute],
        sig: &'ast Signature,
        body: Option<&'ast Block>,
    ) {
        let (prev_test, prev_cfg) = (self.in_cfg_test, self.in_cfg_gated);
        if is_test_item(attrs) {
            self.in_cfg_test = true;
        }
        if declaration_has_non_test_cfg(attrs) {
            self.in_cfg_gated = true;
        }
        self.with_type_params(&sig.generics, |this| this.visit_fn_body(sig, body));
        (self.in_cfg_test, self.in_cfg_gated) = (prev_test, prev_cfg);
    }

    fn visit_fn_body(&mut self, sig: &Signature, body: Option<&Block>) {
        self.visit_signature(sig);
        if let Some(block) = body {
            let mut params = Vec::new();
            collect_fn_arg_bindings(&sig.inputs, &mut params);
            self.locals.push(params);
            self.visit_block(block);
            self.locals.pop();
        }
    }

    pub(super) fn visit_cfg_expr_block(&mut self, node: &syn::ExprBlock) {
        let (pt, pc) = (self.in_cfg_test, self.in_cfg_gated);
        if has_cfg_test(&node.attrs) {
            self.in_cfg_test = true;
        }
        if has_non_test_cfg(&node.attrs) {
            self.in_cfg_gated = true;
        }
        syn::visit::visit_expr_block(self, node);
        (self.in_cfg_test, self.in_cfg_gated) = (pt, pc);
    }

    pub(super) fn visit_local_stmt(&mut self, node: &syn::Local) {
        let (pt, pc) = (self.in_cfg_test, self.in_cfg_gated);
        let local_cfg = has_non_test_cfg(&node.attrs);
        let local_test = has_cfg_test(&node.attrs);
        if local_test {
            self.in_cfg_test = true;
        }
        if local_cfg {
            self.in_cfg_gated = true;
        }
        if let Some(init) = &node.init {
            self.visit_expr(&init.expr);
            if let Some((_, diverge)) = &init.diverge {
                self.visit_expr(diverge);
            }
        }
        self.visit_pat(&node.pat);
        (self.in_cfg_test, self.in_cfg_gated) = (pt, pc);
        if !local_cfg && (!local_test || self.in_cfg_test) {
            if let Some(frame) = self.locals.last_mut() {
                collect_pat_bindings(&node.pat, frame);
            }
        }
    }

    pub(super) fn visit_item_binding(&mut self, node: &syn::Item) {
        let in_test = self.in_cfg_test || item_is_test(node);
        let in_cfg = self.in_cfg_gated || item_has_non_test_cfg(node);
        for (name, ns, is_pat_value) in item_binding_names(node) {
            self.out.item_bindings.push(RustItemBinding {
                mod_path: self.mod_path.clone(),
                scope: self.scope.clone(),
                name,
                in_cfg_test: in_test,
                is_cfg_gated: in_cfg,
                ns,
                is_pat_value,
            });
        }
        self.visit_without_locals(|this| syn::visit::visit_item(this, node));
    }
}
