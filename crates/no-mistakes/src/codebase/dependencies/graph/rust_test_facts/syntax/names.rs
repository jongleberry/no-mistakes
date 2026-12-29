//! What a module declares and which globs it imports.
//! The ordinary graph and Cargo plans resolve names with these.
use super::{Parsed, ScopedPath};
use syn::ext::IdentExt;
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
    Concrete,
    Value,
    Macro,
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

// Other crates can only call a `#[proc_macro]` function as a macro.
fn is_proc_macro(item: &Item) -> bool {
    matches!(item, Item::Fn(i) if i.attrs.iter().any(|a| a.path().is_ident("proc_macro")))
}

impl DeclKind {
    pub(in super::super) fn is_macro(self) -> bool {
        matches!(self, Self::Macro | Self::ExportedMacro)
    }
}

impl Parsed {
    pub(super) fn record_declaration(&mut self, item: &Item) {
        if let Some((name, vis)) = declared(item) {
            let kind = match item {
                Item::Struct(_) | Item::Enum(_) | Item::Union(_) => DeclKind::Concrete,
                Item::Mod(_) => DeclKind::Module,
                item if is_proc_macro(item) => DeclKind::Macro,
                Item::Fn(_) | Item::Const(_) | Item::Static(_) => DeclKind::Value,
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
                    DeclKind::Macro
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

    // The `use` follows the macro, which is textually scoped.
    pub(super) fn show_macro(&mut self, name: &str, visible: Visible) {
        for decl in &mut self.decls {
            if decl.kind == DeclKind::Macro && decl.name == name && decl.scope == self.scope {
                decl.visible = visible;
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
}
