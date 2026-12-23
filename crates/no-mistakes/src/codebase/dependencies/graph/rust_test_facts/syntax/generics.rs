use super::Parsed;
use syn::ext::IdentExt;
use syn::{Generics, ImplItem, Item, TraitItem};

pub(super) fn item_generics(item: &Item) -> Option<&Generics> {
    match item {
        Item::Const(item) => Some(&item.generics),
        Item::Enum(item) => Some(&item.generics),
        Item::Fn(item) => Some(&item.sig.generics),
        Item::Impl(item) => Some(&item.generics),
        Item::Struct(item) => Some(&item.generics),
        Item::Trait(item) => Some(&item.generics),
        Item::TraitAlias(item) => Some(&item.generics),
        Item::Type(item) => Some(&item.generics),
        Item::Union(item) => Some(&item.generics),
        _ => None,
    }
}

pub(super) fn impl_generics(item: &ImplItem) -> Option<&Generics> {
    match item {
        ImplItem::Const(item) => Some(&item.generics),
        ImplItem::Fn(item) => Some(&item.sig.generics),
        ImplItem::Type(item) => Some(&item.generics),
        _ => None,
    }
}

pub(super) fn trait_generics(item: &TraitItem) -> Option<&Generics> {
    match item {
        TraitItem::Const(item) => Some(&item.generics),
        TraitItem::Fn(item) => Some(&item.sig.generics),
        TraitItem::Type(item) => Some(&item.generics),
        _ => None,
    }
}

impl Parsed {
    pub(super) fn add_generic_types(&mut self, generics: Option<&Generics>) {
        if let Some(generics) = generics {
            self.generic_types.extend(
                generics
                    .type_params()
                    .map(|param| param.ident.unraw().to_string()),
            );
            // A constant parameter hides an imported value of the same name.
            self.locals.extend(
                generics
                    .const_params()
                    .map(|param| param.ident.unraw().to_string()),
            );
        }
    }

    pub(super) fn visit_associated_generics(
        &mut self,
        generics: Option<&Generics>,
        visit: impl FnOnce(&mut Self),
    ) {
        let count = self.generic_types.len();
        self.with_locals(|p| {
            p.add_generic_types(generics);
            visit(p);
        });
        self.generic_types.truncate(count);
    }
}
