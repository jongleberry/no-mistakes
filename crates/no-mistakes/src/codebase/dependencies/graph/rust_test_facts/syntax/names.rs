//! What a module declares, which globs it imports and which single names it uses.
//! The ordinary graph resolves names with these. Cargo plans do not read them.
use super::{Parsed, ScopedPath};
use syn::ext::IdentExt;
use syn::visit::{self, Visit};
use syn::{Item, Visibility};

/// The outermost module that can see a name.
#[derive(Clone, Copy)]
pub(in super::super) enum Visible {
    Everywhere,
    /// The ancestor this many modules below the crate root.
    Depth(usize),
    /// The ancestor this many modules above the declaring module.
    Up(usize),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(in super::super) enum DeclKind {
    Module,
    Item,
    /// `#[macro_export]` also declares the macro at the crate root.
    ExportedMacro,
}

pub(in super::super) struct Decl {
    pub(in super::super) scope: Vec<String>,
    pub(in super::super) name: String,
    pub(in super::super) visible: Visible,
    pub(in super::super) kind: DeclKind,
}

pub(in super::super) struct GlobUse {
    pub(in super::super) path: ScopedPath,
    pub(in super::super) visible: Visible,
}

pub(super) fn visibility(vis: &Visibility) -> Visible {
    match vis {
        Visibility::Public(_) => Visible::Everywhere,
        Visibility::Inherited => Visible::Up(0),
        Visibility::Restricted(limit) => {
            let segments = &limit.path.segments;
            let supers = segments.iter().filter(|s| s.ident == "super").count();
            let from_root = segments.first().is_some_and(|s| s.ident == "crate");
            match (supers, limit.path.is_ident("self")) {
                (0, false) => Visible::Depth(segments.len() - usize::from(from_root)),
                _ => Visible::Up(supers),
            }
        }
    }
}

fn declared(item: &Item) -> Option<(&syn::Ident, &Visibility)> {
    Some(match item {
        Item::Const(i) => (&i.ident, &i.vis),
        Item::Enum(i) => (&i.ident, &i.vis),
        Item::Fn(i) => (&i.sig.ident, &i.vis),
        Item::Mod(i) => (&i.ident, &i.vis),
        Item::Static(i) => (&i.ident, &i.vis),
        Item::Struct(i) => (&i.ident, &i.vis),
        Item::Trait(i) => (&i.ident, &i.vis),
        Item::Type(i) => (&i.ident, &i.vis),
        Item::Union(i) => (&i.ident, &i.vis),
        // `use` and `extern crate` are bindings, an `impl` has no name, and syn
        // keeps the output of an item macro opaque. Trait aliases are unstable.
        _ => return None,
    })
}

impl Parsed {
    pub(super) fn record_declaration(&mut self, item: &Item) {
        if let Some((name, vis)) = declared(item) {
            let kind = match item {
                Item::Mod(_) => DeclKind::Module,
                _ => DeclKind::Item,
            };
            self.declare(name, visibility(vis), kind);
            if matches!(
                item,
                Item::Struct(_) | Item::Enum(_) | Item::Union(_) | Item::Trait(_) | Item::Type(_)
            ) {
                let types = self
                    .block
                    .map_or(&mut self.types, |i| &mut self.blocks[i].type_names);
                types.push((self.scope.clone(), name.unraw().to_string()));
            }
        } else if let Item::Macro(item) = item {
            if let Some(name) = &item.ident {
                let exported = item.attrs.iter().any(|a| a.path().is_ident("macro_export"));
                let kind = if exported {
                    DeclKind::ExportedMacro
                } else {
                    DeclKind::Item
                };
                self.declare(name, Visible::Up(0), kind);
            }
        } else if let Item::ForeignMod(block) = item {
            for item in &block.items {
                match item {
                    syn::ForeignItem::Fn(i) => {
                        self.declare(&i.sig.ident, visibility(&i.vis), DeclKind::Item);
                    }
                    syn::ForeignItem::Static(i) => {
                        self.declare(&i.ident, visibility(&i.vis), DeclKind::Item);
                    }
                    _ => {}
                }
            }
        }
    }

    pub(super) fn add_glob(&mut self, glob: GlobUse) {
        match self.block {
            Some(index) => self.blocks[index].globs.push(glob),
            None => self.globs.push(glob),
        }
    }

    fn declare(&mut self, name: &syn::Ident, visible: Visible, kind: DeclKind) {
        let decl = Decl {
            scope: self.scope.clone(),
            name: name.unraw().to_string(),
            visible,
            kind,
        };
        match self.block {
            Some(index) => self.blocks[index].decls.push(decl),
            None => self.decls.push(decl),
        }
    }

    /// Keep a name that neither the block nor a generic parameter explains.
    pub(super) fn record_single(&mut self, name: &syn::Ident) {
        let name = name.unraw().to_string();
        if self.generic_types.contains(&name) || matches!(name.as_str(), "self" | "Self") {
            return;
        }
        let key = (self.block, self.scope.clone(), name);
        if !self.single_keys.contains(&key) {
            self.singles.push(ScopedPath {
                block: self.block,
                scope: self.scope.clone(),
                segments: vec![key.2.clone()],
                absolute: false,
                import: Some(false),
            });
            self.single_keys.insert(key);
        }
    }

    pub(super) fn is_local(&self, path: &syn::Path) -> bool {
        path.get_ident()
            .is_some_and(|name| self.locals.iter().any(|local| name.unraw() == local))
    }

    /// Variables bound by `visit` end with it.
    pub(super) fn with_locals(&mut self, visit: impl FnOnce(&mut Self)) {
        let outer = self.locals.len();
        visit(self);
        self.locals.truncate(outer);
    }

    // The initializer and the iterated value cannot see the new variables.
    pub(super) fn visit_let(&mut self, local: &syn::Local) {
        if let Some(init) = &local.init {
            visit::visit_local_init(self, init);
        }
        self.visit_pat(&local.pat);
    }

    pub(super) fn visit_for(&mut self, l: &syn::ExprForLoop) {
        self.visit_expr(&l.expr);
        self.with_locals(|p| {
            p.visit_pat(&l.pat);
            p.visit_block(&l.body);
        });
    }

    pub(super) fn finish_names(&mut self) {
        let decls = self.decls.iter().map(|d| (&d.scope, &d.name));
        let bindings = self.bindings.iter().map(|b| (&b.path.scope, &b.name));
        let own: crate::fx::FxHashSet<_> = decls.chain(bindings).collect();
        self.singles
            .retain(|single| !own.contains(&(&single.scope, &single.segments[0])));
        self.single_keys = Default::default();
    }
}
