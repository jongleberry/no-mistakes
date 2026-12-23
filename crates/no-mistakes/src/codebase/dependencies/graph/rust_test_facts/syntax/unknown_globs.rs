//! Whether any `use` in a file, at any depth, can bring any macro into scope.
use super::imports::{globs, Glob};
use syn::visit::Visit;

struct Unknown(bool);

pub(super) fn any(syntax: &syn::File) -> bool {
    let mut unknown = Unknown(globs(syntax.items.iter()) == Glob::Unknown);
    unknown.visit_file(syntax);
    unknown.0
}

impl<'ast> Visit<'ast> for Unknown {
    fn visit_block(&mut self, block: &'ast syn::Block) {
        let items = block.stmts.iter().filter_map(|statement| match statement {
            syn::Stmt::Item(item) => Some(item),
            _ => None,
        });
        self.0 |= globs(items) == Glob::Unknown;
        syn::visit::visit_block(self, block);
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if let Some((_, items)) = &module.content {
            self.0 |= globs(items.iter()) == Glob::Unknown;
        }
        syn::visit::visit_item_mod(self, module);
    }
}
