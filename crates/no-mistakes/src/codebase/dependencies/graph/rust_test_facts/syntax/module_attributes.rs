use super::written_path::comma;
use proc_macro2::TokenStream;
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
        return emitted(meta).is_some_and(|all| !all.is_empty() && all.iter().all(lint_only));
    }
    ["allow", "expect", "warn", "deny", "forbid"]
        .iter()
        .any(|lint_level| list.path.is_ident(lint_level))
}

/// Every attribute that a `cfg_attr` can add, whether or not its condition is
/// true in a given test build.
pub(super) fn emitted(meta: &Meta) -> Option<Vec<Meta>> {
    let args = meta.require_list().ok()?;
    let args = args.parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated);
    // The first argument is the condition.
    Some(args.ok()?.into_iter().skip(1).collect())
}

pub(super) fn module_path(module: &syn::ItemMod) -> Option<PathBuf> {
    module
        .attrs
        .iter()
        .find_map(|attribute| path_value(&attribute.meta))
}

/// The literal paths `cfg_attr` can give a module, and whether only a test
/// build takes each.
pub(super) fn conditional_paths(attributes: &[syn::Attribute]) -> Vec<(PathBuf, bool)> {
    let mut paths = Vec::new();
    for attribute in attributes {
        if attribute.path().is_ident("cfg_attr") {
            add_conditional_paths(&attribute.meta, false, &mut paths);
        }
    }
    paths
}

fn add_conditional_paths(meta: &Meta, test_only: bool, paths: &mut Vec<(PathBuf, bool)>) {
    let Meta::List(list) = meta else {
        return;
    };
    // The first argument is the condition. `true` is one, and no attribute.
    let mut arguments = list.tokens.clone().into_iter();
    let condition: TokenStream = arguments.by_ref().take_while(|t| !comma(t)).collect();
    let condition = syn::parse2::<Meta>(condition);
    let test_only = condition.is_ok_and(|meta| requires_test(&meta)) || test_only;
    let attributes = Punctuated::<Meta, Token![,]>::parse_terminated;
    let Ok(emitted) = attributes.parse2(arguments.collect()) else {
        return;
    };
    for emitted in &emitted {
        if emitted.path().is_ident("cfg_attr") {
            add_conditional_paths(emitted, test_only, paths);
        } else if let Some(path) = path_value(emitted) {
            paths.push((path, test_only));
        }
    }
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

/// Whether a build without tests keeps `item` as something other code can use.
/// A private `use` only brings names in.
pub(super) fn product_item(item: &syn::Item) -> bool {
    let private_use =
        matches!(item, syn::Item::Use(i) if matches!(i.vis, syn::Visibility::Inherited));
    !private_use && !test_gated(item)
}

/// Whether only a test build compiles `item`.
pub(in super::super) fn test_gated(item: &syn::Item) -> bool {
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
    tests_only(attributes)
}

fn tests_only(attributes: &[syn::Attribute]) -> bool {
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
        self.gated(test_gated(item), |p| syn::visit::visit_item(p, item));
    }

    pub(super) fn visit_gated_impl_item(&mut self, item: &syn::ImplItem) {
        use syn::ImplItem;
        let attributes: &[syn::Attribute] = match item {
            ImplItem::Const(i) => &i.attrs,
            ImplItem::Fn(i) => &i.attrs,
            ImplItem::Type(i) => &i.attrs,
            ImplItem::Macro(i) => &i.attrs,
            _ => &[],
        };
        self.gated(tests_only(attributes), |p| {
            syn::visit::visit_impl_item(p, item);
        });
    }

    pub(super) fn visit_gated_trait_item(&mut self, item: &syn::TraitItem) {
        use syn::TraitItem;
        let attributes: &[syn::Attribute] = match item {
            TraitItem::Const(i) => &i.attrs,
            TraitItem::Fn(i) => &i.attrs,
            TraitItem::Type(i) => &i.attrs,
            TraitItem::Macro(i) => &i.attrs,
            _ => &[],
        };
        self.gated(tests_only(attributes), |p| {
            syn::visit::visit_trait_item(p, item);
        });
    }

    fn gated(&mut self, tests_only: bool, visit: impl FnOnce(&mut Self)) {
        let depth = usize::from(tests_only);
        self.gated_depth += depth;
        visit(self);
        self.gated_depth -= depth;
    }
}
