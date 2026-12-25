//! Recognize Tokio permits only with type evidence from this file.
use super::{BTreeMap, BTreeSet, Expr, Item, Type, UseTree};
use crate::codebase::postgres::prepared::held::{imports::deref, unparen};
use syn::{GenericArgument, ImplItem, Member, PathArguments, ReturnType};

#[derive(Default, Clone)]
pub(super) struct Permits {
    imports: BTreeMap<String, String>,
    fields: BTreeMap<String, BTreeSet<String>>,
    methods: BTreeMap<String, BTreeSet<String>>,
    receivers: BTreeMap<String, String>,
}

const SEMAPHORE: &str = "tokio::sync::Semaphore";
const ARC: &str = "std::sync::Arc";

impl Permits {
    pub(super) fn add(&mut self, items: &[Item]) {
        for item in items {
            if let Item::Use(u) = item {
                self.import(&u.tree, "");
            }
        }
        for item in items {
            let Item::Struct(s) = item else { continue };
            for field in &s.fields {
                if let Some(name) = &field.ident {
                    if self.is_semaphore(&field.ty) {
                        self.fields
                            .entry(s.ident.to_string())
                            .or_default()
                            .insert(name.to_string());
                    }
                }
            }
        }
        for item in items {
            let Item::Impl(implementation) = item else {
                continue;
            };
            let Type::Path(owner) = deref(&implementation.self_ty) else {
                continue;
            };
            if owner.qself.is_some() {
                continue;
            }
            let Some(owner) = owner
                .path
                .segments
                .last()
                .map(|segment| segment.ident.to_string())
            else {
                continue;
            };
            for child in &implementation.items {
                let ImplItem::Fn(method) = child else {
                    continue;
                };
                let ReturnType::Type(_, output) = &method.sig.output else {
                    continue;
                };
                if self.is_semaphore(output) {
                    self.methods
                        .entry(owner.clone())
                        .or_default()
                        .insert(method.sig.ident.to_string());
                }
            }
        }
    }

    fn import(&mut self, tree: &UseTree, prefix: &str) {
        let (original, local) = match tree {
            UseTree::Path(p) => return self.import(&p.tree, &format!("{prefix}{}::", p.ident)),
            UseTree::Group(g) => {
                for item in &g.items {
                    self.import(item, prefix);
                }
                return;
            }
            UseTree::Name(n) => (&n.ident, &n.ident),
            UseTree::Rename(r) => (&r.ident, &r.rename),
            UseTree::Glob(_) => return,
        };
        let path = format!("{prefix}{original}");
        if matches!(path.as_str(), SEMAPHORE | ARC) {
            self.imports.insert(local.to_string(), path);
        }
    }

    fn resolve(&self, path: &syn::Path, constructor: bool) -> String {
        let mut segments = path.segments.iter().map(|s| s.ident.to_string());
        if constructor && segments.next_back().as_deref() != Some("new") {
            return String::new();
        }
        let name = segments.collect::<Vec<_>>().join("::");
        self.imports.get(&name).cloned().unwrap_or(name)
    }

    pub(super) fn is_semaphore(&self, ty: &Type) -> bool {
        let Type::Path(p) = deref(ty) else {
            return false;
        };
        match self.resolve(&p.path, false).as_str() {
            SEMAPHORE => true,
            ARC => {
                let PathArguments::AngleBracketed(args) =
                    &p.path.segments.last().unwrap().arguments
                else {
                    return false;
                };
                matches!(args.args.first(), Some(GenericArgument::Type(inner)) if self.is_semaphore(inner))
            }
            _ => false,
        }
    }

    pub(super) fn forget(&mut self, name: &str) {
        self.receivers.remove(name);
    }

    pub(super) fn remove(&mut self, name: &str) {
        self.imports.remove(name);
        self.fields.remove(name);
        self.methods.remove(name);
        self.receivers.remove(name);
    }

    pub(super) fn declare(&mut self, name: &str, ty: &Type) {
        let Type::Path(p) = deref(ty) else { return };
        if p.qself.is_some() || p.path.segments.len() != 1 {
            return;
        }
        if let Some(segment) = p.path.segments.last() {
            self.receivers
                .insert(name.into(), segment.ident.to_string());
        }
    }

    pub(super) fn declare_owner(&mut self, name: &str, owner: &syn::Ident) {
        self.receivers.insert(name.into(), owner.to_string());
    }

    pub(super) fn initializer(&self, expr: &Expr) -> bool {
        match unparen(expr) {
            Expr::Call(call) => {
                let Expr::Path(p) = &*call.func else {
                    return false;
                };
                match self.resolve(&p.path, true).as_str() {
                    SEMAPHORE => true,
                    ARC => call.args.first().is_some_and(|arg| self.initializer(arg)),
                    _ => false,
                }
            }
            Expr::MethodCall(m) if m.method == "clone" && m.args.is_empty() => {
                self.initializer(&m.receiver)
            }
            Expr::MethodCall(m) if m.args.is_empty() => {
                let Some(base) = super::super::owned(&m.receiver) else {
                    return false;
                };
                self.receivers
                    .get(&base)
                    .and_then(|ty| self.methods.get(ty))
                    .is_some_and(|methods| methods.contains(&m.method.to_string()))
            }
            Expr::Field(field) => {
                let Member::Named(member) = &field.member else {
                    return false;
                };
                let Some(base) = super::super::owned(&field.base) else {
                    return false;
                };
                self.receivers
                    .get(&base)
                    .and_then(|ty| self.fields.get(ty))
                    .is_some_and(|fields| fields.contains(&member.to_string()))
            }
            _ => false,
        }
    }
}
