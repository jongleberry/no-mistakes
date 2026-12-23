//! Every function body of a file, each with the names its module resolves.
//!
//! A bare call reaches only the free functions of the same module, so helpers
//! are collected per module. Methods are analyzed but are never helpers.

use super::body::analyze;
use super::classify::local_helpers;
use super::origins::Origins;
use super::Site;
use syn::{ImplItem, Item, ItemFn, TraitItem, Type};

pub(super) fn module(items: &[Item], origins: &Origins, sites: &mut Vec<Site>) {
    let functions = items.iter().filter_map(|item| match item {
        Item::Fn(function) => Some(function),
        _ => None,
    });
    let helpers = local_helpers(functions, origins);
    for item in items {
        match item {
            Item::Fn(ItemFn { sig, block, .. }) => {
                analyze(sig, block, origins.scoped(sig, None), &helpers, sites);
            }
            Item::Impl(block) => {
                let self_type = type_name(&block.self_ty);
                for member in &block.items {
                    let ImplItem::Fn(method) = member else {
                        continue;
                    };
                    let scoped = origins.scoped(&method.sig, self_type.as_deref());
                    analyze(&method.sig, &method.block, scoped, &helpers, sites);
                }
            }
            Item::Trait(declaration) => {
                for member in &declaration.items {
                    let TraitItem::Fn(method) = member else {
                        continue;
                    };
                    let Some(block) = &method.default else {
                        continue;
                    };
                    let scoped = origins.scoped(&method.sig, None);
                    analyze(&method.sig, block, scoped, &helpers, sites);
                }
            }
            Item::Mod(nested) => {
                if let Some((_, items)) = &nested.content {
                    module(items, &Origins::nested(items, origins), sites);
                }
            }
            _ => {}
        }
    }
}

fn type_name(ty: &Type) -> Option<String> {
    let Type::Path(path) = ty else { return None };
    Some(path.path.segments.last()?.ident.to_string())
}
