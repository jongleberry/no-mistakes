//! What each module and block declares, so a path can be traced to a static
//! or a function of the same file that holds the SDK client.

mod named;
mod resolve;

use named::Named;
use proc_macro2::{TokenStream, TokenTree};
pub(super) use resolve::{Access, Res};
use rustc_hash::FxHashMap;
use syn::{Block, Item, ReturnType, Stmt, UseTree};

enum Def {
    Static(Option<Named>),
    /// The return type, the names of the generic parameters and the offset
    /// that identifies the function.
    Function(Option<Named>, Vec<String>, usize),
    Module,
    Import(Vec<String>),
    Other,
}

#[derive(Default)]
pub(super) struct ItemScope {
    names: FxHashMap<String, Vec<Def>>,
    globs: Vec<Vec<String>>,
}

/// Items by inline module path, `""` being the file itself.
#[derive(Default)]
pub(super) struct ModuleItems(FxHashMap<String, ItemScope>);

impl std::fmt::Debug for ModuleItems {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

impl ModuleItems {
    pub(super) fn from_file(file: &syn::File) -> Self {
        let mut modules = Self::default();
        modules.collect(&file.items, &mut Vec::new());
        modules
    }

    fn collect(&mut self, items: &[Item], path: &mut Vec<String>) {
        let mut scope = ItemScope::default();
        for item in items {
            scope.add(item);
            if let Item::Mod(module) = item {
                if let Some((_, items)) = &module.content {
                    path.push(module.ident.to_string());
                    self.collect(items, path);
                    path.pop();
                }
            }
        }
        self.0.insert(path.join("::"), scope);
    }
}

impl ItemScope {
    pub(super) fn from_block(block: &Block) -> Self {
        let mut scope = Self::default();
        for stmt in &block.stmts {
            match stmt {
                Stmt::Item(item) => scope.add(item),
                Stmt::Macro(stmt) => scope.add_declared(stmt.mac.tokens.clone(), false),
                _ => {}
            }
        }
        scope
    }

    fn define(&mut self, name: &syn::Ident, def: Def) {
        self.names.entry(name.to_string()).or_default().push(def);
    }

    fn add(&mut self, item: &Item) {
        match item {
            Item::Static(item) => self.define(&item.ident, Def::Static(Named::from_type(&item.ty))),
            Item::Fn(item) => {
                let generics = item.sig.generics.type_params();
                let returned = match &item.sig.output {
                    ReturnType::Type(_, ty) => Named::from_type(ty),
                    ReturnType::Default => None,
                };
                let generics = generics.map(|p| p.ident.to_string()).collect();
                let id = item.sig.ident.span().byte_range().start;
                self.define(&item.sig.ident, Def::Function(returned, generics, id));
            }
            Item::Mod(item) => self.define(&item.ident, Def::Module),
            Item::Use(item) => self.add_use(&item.tree, &mut Vec::new()),
            Item::Const(item) => self.define(&item.ident, Def::Other),
            Item::Struct(item) => self.define(&item.ident, Def::Other),
            Item::Enum(item) => self.define(&item.ident, Def::Other),
            Item::Union(item) => self.define(&item.ident, Def::Other),
            Item::Type(item) => self.define(&item.ident, Def::Other),
            Item::Trait(item) => self.define(&item.ident, Def::Other),
            Item::Macro(item) => self.add_declared(item.mac.tokens.clone(), false),
            _ => {}
        }
    }

    /// A macro may declare the names it is given after these keywords. Its
    /// expansion is unknown, so they hide any other item of that name.
    fn add_declared(&mut self, tokens: TokenStream, mut declares: bool) {
        for token in tokens {
            match token {
                TokenTree::Ident(id)
                    if ["static", "const", "fn", "ref"].iter().any(|k| id == *k) =>
                {
                    declares = true;
                }
                TokenTree::Ident(id) if id == "mut" => {}
                TokenTree::Ident(id) => {
                    if declares {
                        self.define(&id, Def::Other);
                    }
                    declares = false;
                }
                TokenTree::Group(group) => self.add_declared(group.stream(), false),
                _ => declares = false,
            }
        }
    }

    fn add_use(&mut self, tree: &UseTree, prefix: &mut Vec<String>) {
        match tree {
            UseTree::Path(path) => {
                prefix.push(path.ident.to_string());
                self.add_use(&path.tree, prefix);
                prefix.pop();
            }
            UseTree::Name(name) if name.ident == "self" => {
                if let Some(local) = prefix.last() {
                    let def = Def::Import(prefix.clone());
                    self.names.entry(local.clone()).or_default().push(def);
                }
            }
            UseTree::Name(name) => {
                let path = [prefix.as_slice(), &[name.ident.to_string()]].concat();
                self.define(&name.ident, Def::Import(path));
            }
            UseTree::Rename(rename) => {
                let mut path = prefix.clone();
                if rename.ident != "self" {
                    path.push(rename.ident.to_string());
                }
                self.define(&rename.rename, Def::Import(path));
            }
            UseTree::Glob(_) => self.globs.push(prefix.clone()),
            UseTree::Group(group) => {
                for tree in &group.items {
                    self.add_use(tree, prefix);
                }
            }
        }
    }
}
