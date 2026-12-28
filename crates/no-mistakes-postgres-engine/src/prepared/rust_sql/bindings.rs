use std::collections::{BTreeMap, BTreeSet};
use syn::{
    ext::IdentExt, visit::Visit, Block, ExprClosure, Generics, ImplItemFn, Item, ItemFn, ItemMod,
    ItemUse, PatIdent, Path, Signature, TraitItemFn,
};

mod imports;
mod local_sql;
use imports::walk;

#[derive(Default)]
pub(super) struct Bindings {
    sql: local_sql::Locals,
    aliases: BTreeMap<String, Import>,
    names: BTreeMap<String, usize>,
    blocked: BTreeSet<String>,
    glob: bool,
    macro_names: BTreeSet<String>,
}

enum Import {
    Namespace(bool),
    Function(String, bool),
}

impl Bindings {
    pub(super) fn collect(items: &[Item]) -> Self {
        let mut bindings = Self::default();
        for item in items {
            if let Item::Use(import) = item {
                walk(&import.tree, &mut Vec::new(), &mut |segments, local| {
                    let absolute = import.leading_colon.is_some();
                    let target = match segments {
                        [krate] if krate == "sqlx" => Import::Namespace(absolute),
                        [krate, name] if krate == "sqlx" => {
                            Import::Function(name.clone(), absolute)
                        }
                        _ => return,
                    };
                    bindings.aliases.insert(local.to_string(), target);
                });
            }
        }
        for item in items {
            bindings.visit_item(item);
        }
        bindings
    }

    pub(super) fn nested(&self, items: &[Item], local_scopes: &[Self]) -> Self {
        let mut bindings = Self::collect(items);
        bindings
            .macro_names
            .extend(self.macro_names.iter().cloned());
        bindings.macro_names.extend(
            local_scopes
                .iter()
                .flat_map(|scope| scope.macro_names.iter().cloned()),
        );
        bindings
    }

    pub(super) fn generics(generics: &Generics) -> Self {
        Self {
            blocked: generics
                .type_params()
                .map(|parameter| parameter.ident.unraw().to_string())
                .collect(),
            ..Self::default()
        }
    }

    pub(super) fn function(signature: &Signature, body: &Block) -> Self {
        let mut bindings = Self::generics(&signature.generics);
        bindings.visit_signature(signature);
        bindings.visit_block(body);
        bindings
    }

    pub(super) fn closure(closure: &ExprClosure) -> Self {
        let mut bindings = Self::default();
        for argument in &closure.inputs {
            bindings.visit_pat(argument);
        }
        bindings.visit_expr(&closure.body);
        bindings
    }

    pub(super) fn shadows(&self, name: &str) -> bool {
        self.glob
            || self.names.contains_key(name)
            || self.blocked.contains(name)
            || self.macro_names.contains(name)
    }

    pub(super) fn resolve(&self, path: &Path, is_macro: bool) -> Option<String> {
        let mut segments = path.segments.iter();
        let first = segments.next()?.ident.unraw().to_string();
        let second = segments.next();
        if segments.next().is_some() {
            return None;
        }
        if path.leading_colon.is_some() {
            return (first == "sqlx")
                .then_some(second?)
                .map(|s| s.ident.unraw().to_string());
        }
        if self.glob
            || self.blocked.contains(&first)
            || (is_macro && second.is_none() && self.macro_names.contains(&first))
        {
            return None;
        }
        let count = self.names.get(&first).copied().unwrap_or_default();
        let namespace = matches!(self.aliases.get("sqlx"), Some(Import::Namespace(_)));
        let external = !self.blocked.contains("sqlx")
            && self.names.get("sqlx").copied().unwrap_or(0) == usize::from(namespace);
        match (count, self.aliases.get(&first), second) {
            (0, _, Some(name)) if first == "sqlx" && external => {
                Some(name.ident.unraw().to_string())
            }
            (1, Some(Import::Namespace(absolute)), Some(name)) if *absolute || external => {
                Some(name.ident.unraw().to_string())
            }
            (1, Some(Import::Function(name, absolute)), None) if *absolute || external => {
                Some(name.clone())
            }
            _ => None,
        }
    }
}

impl<'ast> Visit<'ast> for Bindings {
    fn visit_item_use(&mut self, item: &'ast ItemUse) {
        self.glob |= walk(&item.tree, &mut Vec::new(), &mut |_, local| {
            self.sql.values.remove(local);
            *self.names.entry(local.to_string()).or_default() += 1;
        });
    }

    fn visit_item(&mut self, item: &'ast Item) {
        if let Some(ident) = value_item_name(item).or_else(|| type_item_name(item)) {
            self.sql.values.remove(&ident.unraw().to_string());
            self.blocked.insert(ident.unraw().to_string());
        }
        if let Item::Macro(item) = item {
            if let Some(name) = &item.ident {
                self.macro_names.insert(name.unraw().to_string());
            }
        }
        syn::visit::visit_item(self, item);
    }

    fn visit_item_fn(&mut self, _: &'ast ItemFn) {}

    fn visit_impl_item_fn(&mut self, _: &'ast ImplItemFn) {}

    fn visit_trait_item_fn(&mut self, _: &'ast TraitItemFn) {}

    fn visit_expr_closure(&mut self, _: &'ast ExprClosure) {}

    fn visit_item_mod(&mut self, module: &'ast ItemMod) {
        self.blocked.insert(module.ident.unraw().to_string());
    }

    fn visit_macro(&mut self, invocation: &'ast syn::Macro) {
        self.sql.discard_macro_inputs(invocation.tokens.clone());
    }

    fn visit_block(&mut self, block: &'ast Block) {
        let end = block.brace_token.span.close().byte_range().start;
        let outer = std::mem::replace(&mut self.sql.end, end);
        syn::visit::visit_block(self, block);
        self.sql.end = outer;
    }

    fn visit_local(&mut self, local: &'ast syn::Local) {
        self.remember(local);
        syn::visit::visit_local(self, local);
    }

    fn visit_pat_ident(&mut self, pattern: &'ast PatIdent) {
        let name = pattern.ident.unraw().to_string();
        if !self.blocked.insert(name.clone()) {
            self.sql.values.remove(&name);
        }
        syn::visit::visit_pat_ident(self, pattern);
    }
}

mod items;
use items::{type_item_name, value_item_name};
