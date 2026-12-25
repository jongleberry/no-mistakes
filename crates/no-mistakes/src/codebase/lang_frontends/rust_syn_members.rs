use std::collections::{BTreeMap, BTreeSet};
use syn::{ImplItem, Item, Type, Visibility};

type Members = BTreeMap<String, BTreeSet<String>>;

/// Each `pub` member of an inherent `impl`, with the names of its types. Another
/// crate can reach no other member.
pub(super) fn impl_members(items: &[Item]) -> Members {
    let mut members = Members::new();
    collect(items, &mut members);
    members
}

fn collect(items: &[Item], out: &mut Members) {
    for item in items {
        match item {
            Item::Mod(module) => {
                if let Some((_, nested)) = &module.content {
                    collect(nested, out);
                }
            }
            Item::Impl(block) if block.trait_.is_none() => {
                let Type::Path(owner) = block.self_ty.as_ref() else {
                    continue;
                };
                let Some(owner) = owner.path.segments.last() else {
                    continue;
                };
                for member in &block.items {
                    let (visibility, name) = match member {
                        ImplItem::Fn(item) => (&item.vis, &item.sig.ident),
                        ImplItem::Const(item) => (&item.vis, &item.ident),
                        ImplItem::Type(item) => (&item.vis, &item.ident),
                        _ => continue,
                    };
                    if matches!(visibility, Visibility::Public(_)) {
                        let types = out.entry(name.to_string()).or_default();
                        types.insert(owner.ident.to_string());
                    }
                }
            }
            _ => {}
        }
    }
}
