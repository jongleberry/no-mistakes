use super::{helpers, pat_names, Block, ItemFn, RustVisitor};
use syn::{FnArg, Signature};

impl RustVisitor {
    pub(super) fn visit_named_function(&mut self, node: &ItemFn) {
        let mut name = node.sig.ident.to_string();
        if !self.fn_stack.is_empty() || self.module_depth != 0 {
            name = format!("{name}\0{}", node.sig.ident.span().start().line);
        }
        if node.sig.asyncness.is_some() {
            self.scan.async_functions.insert(name.clone());
        }
        self.visit_fn(name, &node.sig.inputs, &node.block);
    }

    pub(super) fn visit_associated_function(&mut self, signature: &Signature, block: &Block) {
        let name = format!(
            "{}\0{}",
            signature.ident,
            signature.ident.span().start().line
        );
        self.visit_fn(name, &signature.inputs, block);
    }
    fn visit_fn<'ast>(
        &mut self,
        name: String,
        inputs: &'ast syn::punctuated::Punctuated<FnArg, syn::token::Comma>,
        block: &'ast Block,
    ) {
        let mut shadows: Vec<String> = inputs
            .iter()
            .filter_map(|arg| match arg {
                FnArg::Typed(pat_type) => Some(pat_names(&pat_type.pat)),
                FnArg::Receiver(_) => None,
            })
            .flatten()
            .collect();
        shadows.extend(helpers::local_bindings(block));
        if self.module_depth != 0 {
            shadows.push("*".to_owned());
        }
        shadows.extend(
            self.shadow_stack
                .last()
                .unwrap_or(&self.module_bindings)
                .iter()
                .cloned(),
        );
        self.scan.functions.push(name.clone());
        self.scan.shadows.push((name.clone(), shadows.clone()));
        let saved = std::mem::take(&mut self.loop_stack);
        self.fn_stack.push(name);
        self.shadow_stack.push(shadows);
        self.scoped(Vec::new(), |this| syn::visit::visit_block(this, block));
        self.shadow_stack.pop();
        self.fn_stack.pop();
        self.loop_stack = saved;
    }
}
