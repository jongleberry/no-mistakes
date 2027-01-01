use syn::meta::ParseNestedMeta;
use syn::{punctuated::Punctuated, Attribute, Expr, Item, Meta, Token};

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
    attrs
        .iter()
        .any(|attr| attr.path().is_ident("cfg_attr") || non_test_gate(attr))
}

fn non_test_gate(attr: &Attribute) -> bool {
    attr.path().is_ident("cfg") && !is_pure_cfg_test(attr)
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
    match item {
        Item::Enum(_) | Item::Struct(_) | Item::Fn(_) | Item::Mod(_) => {
            declaration_has_non_test_cfg(item_attrs(item))
        }
        _ => has_non_test_cfg(item_attrs(item)),
    }
}

pub(super) fn declaration_has_non_test_cfg(attrs: &[Attribute]) -> bool {
    attrs.iter().any(|attr| {
        if attr.path().is_ident("cfg_attr") {
            return can_remove(&attr.meta, changes_declaration);
        }
        non_test_gate(attr)
    })
}

// The predicate is not an applied attribute. Nested cfg can remove the name;
// unknown attribute macros and module path overrides can change lookup too.
fn changes_declaration(meta: &Meta) -> bool {
    ![
        "derive",
        "allow",
        "warn",
        "deny",
        "forbid",
        "expect",
        "doc",
        "serde",
        "non_exhaustive",
        "repr",
        "must_use",
        "deprecated",
        "inline",
        "cold",
    ]
    .iter()
    .any(|name| meta.path().is_ident(*name))
}

pub(super) fn can_remove(meta: &Meta, removes: fn(&Meta) -> bool) -> bool {
    if !meta.path().is_ident("cfg_attr") {
        return removes(meta);
    }
    let Meta::List(list) = meta else { return true };
    let Ok(args) = list.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated) else {
        return true;
    };
    args.iter().skip(1).any(|attr| can_remove(attr, removes))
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
