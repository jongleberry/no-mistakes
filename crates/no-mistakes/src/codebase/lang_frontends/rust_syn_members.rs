use syn::{ImplItem, ItemImpl, Type, Visibility};

type Members = Vec<(String, String)>;

/// Each `pub` member of an inherent `impl`, with the names of its types. Another
/// crate can reach no other member.
pub(super) fn collect_impl(block: &ItemImpl, out: &mut Members, methods: &mut Vec<String>) {
    let Type::Path(owner) = block.self_ty.as_ref() else {
        return;
    };
    let Some(owner) = owner.path.segments.last() else {
        return;
    };
    let mut owner_name = None;
    for member in &block.items {
        let (visibility, name, is_method) = match member {
            ImplItem::Fn(item) => (&item.vis, &item.sig.ident, item.sig.receiver().is_some()),
            ImplItem::Const(item) => (&item.vis, &item.ident, false),
            ImplItem::Type(item) => (&item.vis, &item.ident, false),
            _ => continue,
        };
        if !matches!(visibility, Visibility::Inherited) {
            let name_str = name.to_string();
            if is_method {
                methods.push(name_str.clone());
            }
            if matches!(visibility, Visibility::Public(_)) {
                let owner = owner_name.get_or_insert_with(|| owner.ident.to_string());
                out.push((name_str, owner.clone()));
            }
        }
    }
}

pub(super) fn file_exports_indexed(file: &syn::File) -> bool {
    only_doc_attrs(&file.attrs) && file.items.iter().all(exports_indexed)
}

fn only_doc_attrs(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().all(|attr| attr.path().is_ident("doc"))
}

// Only reject unknown names for item-level and inherent `impl` syntax
// covered by `collect_item_declaration`. Non-doc attributes, macros,
// `pub use`, trait `impl`s, and public `enum` variants or `trait` items
// can introduce unindexed names.
fn exports_indexed(item: &syn::Item) -> bool {
    match item {
        syn::Item::Fn(i) => only_doc_attrs(&i.attrs),
        syn::Item::Struct(i) => only_doc_attrs(&i.attrs),
        syn::Item::Enum(i) => {
            only_doc_attrs(&i.attrs) && (!super::is_public(&i.vis) || i.variants.is_empty())
        }
        syn::Item::Trait(i) => {
            only_doc_attrs(&i.attrs) && (!super::is_public(&i.vis) || i.items.is_empty())
        }
        syn::Item::Type(i) => only_doc_attrs(&i.attrs),
        syn::Item::Const(i) => only_doc_attrs(&i.attrs),
        syn::Item::Static(i) => only_doc_attrs(&i.attrs),
        syn::Item::Use(i) => !super::is_public(&i.vis) && only_doc_attrs(&i.attrs),
        syn::Item::Impl(i) => {
            i.trait_.is_none() && only_doc_attrs(&i.attrs) && i.items.iter().all(impl_indexed)
        }
        syn::Item::Mod(i) => {
            only_doc_attrs(&i.attrs)
                && i.content
                    .as_ref()
                    .is_none_or(|(_, items)| items.iter().all(exports_indexed))
        }
        _ => false,
    }
}

fn impl_indexed(item: &syn::ImplItem) -> bool {
    let attrs = match item {
        syn::ImplItem::Const(i) => &i.attrs,
        syn::ImplItem::Fn(i) => &i.attrs,
        syn::ImplItem::Type(i) => &i.attrs,
        _ => return false,
    };
    only_doc_attrs(attrs)
}

#[cfg(test)]
#[path = "rust_syn_members_tests.rs"]
mod tests;
