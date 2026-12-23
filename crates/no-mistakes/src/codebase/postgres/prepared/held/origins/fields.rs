//! Field access on a value whose struct this file declares.

use super::{BTreeMap, Expr, Item, Origin, Origins, Type};
use crate::codebase::postgres::prepared::held::{imports::deref, unparen};
use syn::{GenericArgument, ItemStruct, Member, PathArguments};

#[derive(Clone)]
pub(super) struct Field {
    origin: Origin,
    /// The field's own type name, for `self.inner.pool`.
    type_name: Option<String>,
}

pub(super) type Structs = BTreeMap<String, BTreeMap<String, Field>>;

/// The written path of a field access, through `&`, parentheses and `clone()`.
fn field_path(expr: &Expr) -> Option<(String, Vec<String>)> {
    match unparen(expr) {
        Expr::Reference(reference) => field_path(&reference.expr),
        Expr::MethodCall(call) if call.method == "clone" && call.args.is_empty() => {
            field_path(&call.receiver)
        }
        Expr::Field(field) => {
            let member = match &field.member {
                Member::Named(member) => member.to_string(),
                Member::Unnamed(index) => index.index.to_string(),
            };
            let (root, mut members) = match unparen(&field.base) {
                Expr::Path(path) => (path.path.get_ident()?.to_string(), Vec::new()),
                base => field_path(base)?,
            };
            members.push(member);
            Some((root, members))
        }
        _ => None,
    }
}

impl Origins {
    /// Classify the declared field types with the pool names known here.
    pub(super) fn index_structs(&mut self, items: &[Item]) {
        for item in items {
            let Item::Struct(declaration) = item else {
                continue;
            };
            let fields = declaration
                .fields
                .iter()
                .enumerate()
                .map(|(index, field)| {
                    let name = field
                        .ident
                        .as_ref()
                        .map_or_else(|| index.to_string(), ToString::to_string);
                    (name, self.field(declaration, &field.ty))
                })
                .collect();
            self.structs.insert(declaration.ident.to_string(), fields);
        }
    }

    fn field(&self, owner: &ItemStruct, ty: &Type) -> Field {
        let ty = shared(deref(ty));
        let type_name = match ty {
            Type::Path(path) => path.path.get_ident().map(ToString::to_string),
            _ => None,
        };
        let generic = type_name.as_ref().is_some_and(|name| {
            owner
                .generics
                .type_params()
                .any(|param| param.ident == name)
        });
        Field {
            origin: if generic {
                Origin::Unknown
            } else {
                self.pool_type(ty)
            },
            type_name,
        }
    }

    /// The path and origin of a field access, or `None` for any other
    /// expression. A struct or field this file cannot see is `Unknown`.
    pub(in super::super) fn field_access(&self, expr: &Expr) -> Option<(String, Origin)> {
        let (root, members) = field_path(expr)?;
        let path = format!("{root}.{}", members.join("."));
        let mut owner = self.permits.type_of(&root).cloned();
        let mut origin = Origin::Unknown;
        for member in &members {
            let field = owner
                .and_then(|owner| self.structs.get(&owner))
                .and_then(|fields| fields.get(member));
            origin = field.map_or(Origin::Unknown, |field| field.origin);
            owner = field.and_then(|field| field.type_name.clone());
        }
        Some((path, origin))
    }
}

/// `Arc<T>` and `Box<T>` call the methods of `T`.
pub(super) fn shared(ty: &Type) -> &Type {
    let Type::Path(path) = ty else { return ty };
    let Some(last) = path.path.segments.last() else {
        return ty;
    };
    if last.ident != "Arc" && last.ident != "Box" {
        return ty;
    }
    let PathArguments::AngleBracketed(args) = &last.arguments else {
        return ty;
    };
    match args.args.first() {
        Some(GenericArgument::Type(inner)) => shared(inner),
        _ => ty,
    }
}
