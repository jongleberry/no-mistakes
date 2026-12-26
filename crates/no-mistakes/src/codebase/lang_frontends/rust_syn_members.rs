use syn::{ImplItem, ItemImpl, Type, Visibility};

type Members = Vec<(String, String)>;

/// Each `pub` member of an inherent `impl`, with the names of its types. Another
/// crate can reach no other member.
pub(super) fn collect_impl(block: &ItemImpl, out: &mut Members) {
    let Type::Path(owner) = block.self_ty.as_ref() else {
        return;
    };
    let Some(owner) = owner.path.segments.last() else {
        return;
    };
    let mut owner_name = None;
    for member in &block.items {
        let (visibility, name) = match member {
            ImplItem::Fn(item) => (&item.vis, &item.sig.ident),
            ImplItem::Const(item) => (&item.vis, &item.ident),
            ImplItem::Type(item) => (&item.vis, &item.ident),
            _ => continue,
        };
        if matches!(visibility, Visibility::Public(_)) {
            let owner = owner_name.get_or_insert_with(|| owner.ident.to_string());
            out.push((name.to_string(), owner.clone()));
        }
    }
}

pub(super) fn impl_indexed(item: &syn::ImplItem) -> bool {
    match item {
        syn::ImplItem::Const(i) => i.attrs.is_empty(),
        syn::ImplItem::Fn(i) => i.attrs.is_empty(),
        syn::ImplItem::Type(i) => i.attrs.is_empty(),
        _ => false,
    }
}
