use syn::meta::ParseNestedMeta;
use syn::{Attribute, Expr, Token};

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
