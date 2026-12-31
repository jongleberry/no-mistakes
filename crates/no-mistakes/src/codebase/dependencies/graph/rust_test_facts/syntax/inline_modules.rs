use super::conditional::conditional;
use super::module_attributes::{conditional_paths, uncertain_cfg_attr};
use super::unexpanded::nested;
use super::{cfg_test, module_path, Inline, Module, Parsed, Spot};
use std::path::PathBuf;
use syn::ext::IdentExt;
use syn::spanned::Spanned;
use syn::visit;

impl Parsed {
    pub(super) fn record_module(&mut self, module: &syn::ItemMod) {
        // Imports from an enclosing module are not inherited by nested modules.
        let outer = self.embed_scope;
        self.embed_scope.enter_module();
        let enclosing_glob = self.glob;
        self.glob = module
            .content
            .as_ref()
            .map(|(_, items)| super::imports::globs(items.iter(), &mut self.embed_scope))
            .unwrap_or_default();
        let conditional = conditional_paths(&module.attrs);
        if module.content.is_some() {
            let path = module_path(module);
            let name = module.ident.unraw().to_string();
            let mut paths: Vec<_> = conditional.into_iter().map(|(path, _)| path).collect();
            let name = path.is_none().then_some(name.as_str());
            paths.extend(path);
            let inner = nested(&self.directories, name, &paths);
            let around = std::mem::replace(&mut self.directories, inner);
            self.visit_module(module, Vec::new());
            self.directories = around;
        } else {
            self.other_module_files(module, &conditional);
            self.visit_module(module, conditional);
        }
        self.glob = enclosing_glob;
        self.embed_scope = outer;
    }

    pub(super) fn spot(&self) -> Spot {
        Spot {
            scope: self.scope.clone(),
            below: Vec::new(),
            in_block: self.block.is_some(),
        }
    }

    /// The files that `modules` does not lead to: of a module in a function,
    /// and in a folder that a `cfg_attr` gives an inline module around it.
    fn other_module_files(&mut self, module: &syn::ItemMod, conditional: &[(PathBuf, bool)]) {
        let attached = (self.directory.clone(), self.source_relative);
        let line = module.ident.span().start().line;
        let name = module.ident.unraw().to_string();
        for directory in &self.directories {
            if self.block.is_none() && *directory == attached {
                continue;
            }
            let path = module_path(module);
            let file = Module::in_directory(&name, directory, path, conditional.to_vec());
            self.unexpanded.module_file(line, file, self.spot());
        }
    }

    fn visit_module(&mut self, module: &syn::ItemMod, conditional_paths: Vec<(PathBuf, bool)>) {
        let name = module.ident.unraw().to_string();
        let mut gates = Vec::new();
        for attr in module.attrs.iter().filter(|a| a.path().is_ident("cfg")) {
            if let Ok(meta) = attr.parse_args::<syn::Meta>() {
                feature_gates(&meta, &mut gates);
            }
        }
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
        if conditional(&module.attrs) {
            self.conditional_modules
                .push((self.scope.clone(), name.clone()));
        }
        if module.content.is_none() {
            self.modules.push(Module {
                scope: self.scope.clone(),
                name,
                directory: self.directory.clone(),
                source_relative: self.source_relative,
                path,
                features: gates,
                conditional_paths,
                test_only: self.test_module_depth > 0 || module.attrs.iter().any(cfg_test),
            });
        } else {
            let mut scope = self.scope.clone();
            scope.push(name.clone());
            self.feature_modules.push((scope, gates));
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

// Only positive conjuncts prove that a module needs a particular feature.
fn feature_gates(meta: &syn::Meta, out: &mut Vec<String>) {
    if let syn::Meta::NameValue(pair) = meta {
        if pair.path.is_ident("feature") {
            if let syn::Expr::Lit(syn::ExprLit {
                lit: syn::Lit::Str(name),
                ..
            }) = &pair.value
            {
                out.push(name.value());
            }
        }
    } else if let syn::Meta::List(list) = meta {
        if list.path.is_ident("all") {
            if let Ok(items) = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            ) {
                for item in items {
                    feature_gates(&item, out);
                }
            }
        }
    }
}
