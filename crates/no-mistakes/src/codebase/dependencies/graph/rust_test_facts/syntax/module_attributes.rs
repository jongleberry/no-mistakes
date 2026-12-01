use std::path::PathBuf;
use syn::parse::{Parse, Parser};

pub(super) fn cfg_test(attribute: &syn::Attribute) -> bool {
    attribute.path().is_ident("cfg")
        && syn::Meta::parse
            .parse2(match &attribute.meta {
                syn::Meta::List(list) => list.tokens.clone(),
                _ => return false,
            })
            .is_ok_and(|meta| requires_test(&meta))
}

fn requires_test(meta: &syn::Meta) -> bool {
    match meta {
        syn::Meta::Path(path) => path.is_ident("test"),
        syn::Meta::List(list) => {
            let Ok(terms) = list.parse_args_with(
                syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated,
            ) else {
                return false;
            };
            if list.path.is_ident("all") {
                terms.iter().any(requires_test)
            } else {
                list.path.is_ident("any") && !terms.is_empty() && terms.iter().all(requires_test)
            }
        }
        syn::Meta::NameValue(_) => false,
    }
}

pub(super) fn module_path(module: &syn::ItemMod) -> Option<PathBuf> {
    module.attrs.iter().find_map(|attribute| {
        let syn::Meta::NameValue(meta) = &attribute.meta else {
            return None;
        };
        let syn::Expr::Lit(value) = &meta.value else {
            return None;
        };
        let syn::Lit::Str(literal) = &value.lit else {
            return None;
        };
        meta.path
            .is_ident("path")
            .then(|| PathBuf::from(literal.value()))
    })
}
