use std::path::PathBuf;
use syn::parse::{Parse, Parser};
use syn::punctuated::Punctuated;
use syn::{Meta, Token};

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

pub(super) fn uncertain_cfg_attr(attribute: &syn::Attribute) -> bool {
    attribute.path().is_ident("cfg_attr") && !lint_only(&attribute.meta)
}

fn lint_only(meta: &Meta) -> bool {
    let Meta::List(list) = meta else {
        return false;
    };
    if list.path.is_ident("cfg_attr") {
        // The first argument is the condition. Inspect every emitted attribute
        // regardless of whether the condition is true for a given test build.
        return list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .is_ok_and(|args| args.len() > 1 && args.iter().skip(1).all(lint_only));
    }
    ["allow", "expect", "warn", "deny", "forbid"]
        .iter()
        .any(|lint_level| list.path.is_ident(lint_level))
}

pub(super) fn module_path(module: &syn::ItemMod) -> Option<PathBuf> {
    module
        .attrs
        .iter()
        .find_map(|attribute| path_value(&attribute.meta))
}

fn path_value(meta: &Meta) -> Option<PathBuf> {
    let Meta::NameValue(meta) = meta else {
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
}

/// Every literal `path` that a `cfg_attr` can emit, under any condition.
pub(super) fn conditional_paths(attributes: &[syn::Attribute]) -> Vec<PathBuf> {
    fn collect(meta: &Meta, found: &mut Vec<PathBuf>) {
        let Meta::List(list) = meta else {
            found.extend(path_value(meta));
            return;
        };
        if !list.path.is_ident("cfg_attr") {
            return;
        }
        let arguments = Punctuated::<Meta, Token![,]>::parse_terminated;
        if let Ok(arguments) = list.parse_args_with(arguments) {
            // The first argument is the condition.
            arguments
                .iter()
                .skip(1)
                .for_each(|meta| collect(meta, found));
        }
    }
    let mut found = Vec::new();
    for attribute in attributes {
        if attribute.path().is_ident("cfg_attr") {
            collect(&attribute.meta, &mut found);
        }
    }
    found
}

/// Whether a build without tests keeps `item` as something other code can use.
/// A private `use` only brings names in.
pub(super) fn product_item(item: &syn::Item) -> bool {
    let private_use =
        matches!(item, syn::Item::Use(i) if matches!(i.vis, syn::Visibility::Inherited));
    !private_use && !test_gated(item)
}

/// Whether only a test build compiles `item`.
fn test_gated(item: &syn::Item) -> bool {
    use syn::Item;
    let attributes: &[syn::Attribute] = match item {
        Item::Fn(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::Const(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::Impl(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Use(i) => &i.attrs,
        Item::Macro(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::ExternCrate(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        _ => &[],
    };
    attributes.iter().any(|attribute| {
        cfg_test(attribute)
            || attribute
                .path()
                .segments
                .last()
                .is_some_and(|name| name.ident == "test")
    })
}

impl super::Parsed {
    /// Visits `item`, and marks what is inside it when only tests compile it.
    pub(super) fn visit_gated(&mut self, item: &syn::Item) {
        let gated = usize::from(test_gated(item));
        self.gated_depth += gated;
        syn::visit::visit_item(self, item);
        self.gated_depth -= gated;
    }
}
