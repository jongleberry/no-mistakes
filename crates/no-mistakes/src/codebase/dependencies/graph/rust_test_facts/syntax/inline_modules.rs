use super::module_attributes::{conditional_paths, uncertain_cfg_attr};
use super::{cfg_test, module_path, Inline, Module, Parsed};
use std::path::PathBuf;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::visit;

impl Parsed {
    pub(super) fn record_module(&mut self, module: &syn::ItemMod) {
        // Imports from an enclosing module are not inherited by nested modules.
        let enclosing_glob = self.glob;
        self.glob = module
            .content
            .as_ref()
            .map(|(_, items)| super::imports::globs(items.iter()))
            .unwrap_or_default();
        self.visit_module(module);
        self.glob = enclosing_glob;
    }

    fn visit_module(&mut self, module: &syn::ItemMod) {
        let name = module.ident.unraw().to_string();
        // Graph lookup strips raw prefixes. A conditional path can also
        // replace the file, so neither proves the compiled test names.
        if module.ident != module.ident.unraw() || module.attrs.iter().any(uncertain_cfg_attr) {
            let mut prefix = self.scope.clone();
            prefix.push(name.clone());
            self.uncertain_modules.push(prefix);
        }
        let path = module_path(module);
        if let Some(index) = self.block {
            self.blocks[index]
                .type_names
                .push((self.scope.clone(), name.clone()));
            self.scope.push(name);
            visit::visit_item_mod(self, module);
            self.scope.pop();
            return;
        }
        if module.content.is_none() {
            self.modules.push(Module {
                scope: self.scope.clone(),
                name,
                directory: self.directory.clone(),
                source_relative: self.source_relative,
                path,
                conditional_paths: conditional_paths(&module.attrs),
                test_only: self.test_module_depth > 0 || module.attrs.iter().any(cfg_test),
            });
        } else {
            self.inline_modules.push((self.scope.clone(), name.clone()));
            let previous_source_relative = self.source_relative;
            if self.scope.is_empty() {
                self.source_relative = path.is_some();
            }
            self.scope.push(name.clone());
            let directory = self
                .directory
                .join(path.unwrap_or_else(|| PathBuf::from(&name)));
            let previous = std::mem::replace(&mut self.directory, directory);
            let start = self.paths.len();
            let is_test_module = module.attrs.iter().any(cfg_test);
            self.test_module_depth += usize::from(is_test_module);
            visit::visit_item_mod(self, module);
            self.test_module_depth -= usize::from(is_test_module);
            self.directory = previous;
            self.source_relative = previous_source_relative;
            if is_test_module {
                let paths = if self.test_module_depth == 0 {
                    self.paths.split_off(start)
                } else {
                    self.paths[start..].to_vec()
                };
                self.inline.push(Inline {
                    parent: self.scope[..self.scope.len() - 1].to_vec(),
                    name,
                    line: module.span().start().line,
                    paths,
                });
            }
            self.scope.pop();
        }
    }
}
