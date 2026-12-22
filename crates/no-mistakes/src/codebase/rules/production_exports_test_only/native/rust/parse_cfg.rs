use syn::meta::ParseNestedMeta;
use syn::{Attribute, Expr, Item, Token};

/// `#[cfg(test)]` or `#[cfg(all(…, test))]`: the item only exists under test. `any` and `not`
/// never prove a test gate, so their contents are skipped, as are `name = "value"` predicates.
pub(super) fn has_cfg_test(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if !attr.path().is_ident("cfg") {
            return false;
        }
        let mut found = false;
        let _ = attr.parse_nested_meta(|meta| {
            found |= gates_test(&meta)?;
            Ok(())
        });
        found
    })
}

/// Whether `attrs` carries a non-test `#[cfg(...)]` (anything other than plain `#[cfg(test)]`)
/// or `#[cfg_attr(...)]`. Such a declaration may not exist in every configuration, so it adds a
/// candidate target without hiding globs or outer scopes.
pub(super) fn has_non_test_cfg(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if attr.path().is_ident("cfg_attr") {
            return true;
        }
        attr.path().is_ident("cfg") && !is_pure_cfg_test(attr)
    })
}

fn is_pure_cfg_test(attr: &Attribute) -> bool {
    let mut count = 0usize;
    let mut only_test = true;
    let ok = attr.parse_nested_meta(|meta| {
        count += 1;
        if !meta.path.is_ident("test")
            || meta.input.peek(Token![=])
            || meta.input.peek(syn::token::Paren)
        {
            only_test = false;
        }
        Ok(())
    });
    ok.is_ok() && count == 1 && only_test
}

pub(super) fn item_attrs(item: &Item) -> &[Attribute] {
    match item {
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::Fn(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::TraitAlias(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        _ => &[],
    }
}

pub(super) fn item_has_non_test_cfg(item: &Item) -> bool {
    has_non_test_cfg(item_attrs(item))
}

/// Whether this predicate requires `test`.
fn gates_test(meta: &ParseNestedMeta<'_>) -> syn::Result<bool> {
    if meta.path.is_ident("test") {
        return Ok(true);
    }
    if meta.input.peek(Token![=]) {
        meta.value()?.parse::<Expr>()?;
        return Ok(false);
    }
    if !meta.input.peek(syn::token::Paren) {
        return Ok(false);
    }
    let all = meta.path.is_ident("all");
    let mut found = false;
    meta.parse_nested_meta(|inner| {
        found |= gates_test(&inner)?;
        Ok(())
    })?;
    Ok(all && found)
}
