//! Names the `use` items of one file bring in, at any depth.
use super::imports::{collect_use, globs, Glob};
use crate::fx::FxHashSet;
use syn::visit::Visit;

#[derive(Default)]
pub(super) struct UseNames {
    /// Local names of filesystem and path items, however they are renamed.
    pub(super) reader_aliases: FxHashSet<String>,
    /// A non-standard glob can bring any macro into scope.
    pub(super) unknown_glob: bool,
}

pub(super) fn collect(syntax: &syn::File) -> UseNames {
    let mut names = UseNames::default();
    names.visit_file(syntax);
    names.unknown_glob |= globs(syntax.items.iter()) == Glob::Unknown;
    names
}

impl<'ast> Visit<'ast> for UseNames {
    fn visit_item_use(&mut self, usage: &'ast syn::ItemUse) {
        for (segments, alias) in collect_use(&usage.tree) {
            let filesystem = segments
                .iter()
                .any(|part| matches!(part.as_str(), "fs" | "File" | "Path" | "PathBuf"));
            if let Some(alias) = alias.filter(|_| filesystem) {
                self.reader_aliases.insert(alias);
            }
        }
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        let items = block.stmts.iter().filter_map(|statement| match statement {
            syn::Stmt::Item(item) => Some(item),
            _ => None,
        });
        self.unknown_glob |= globs(items) == Glob::Unknown;
        syn::visit::visit_block(self, block);
    }

    fn visit_item_mod(&mut self, module: &'ast syn::ItemMod) {
        if let Some((_, items)) = &module.content {
            self.unknown_glob |= globs(items.iter()) == Glob::Unknown;
        }
        syn::visit::visit_item_mod(self, module);
    }
}
