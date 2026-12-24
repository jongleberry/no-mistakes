use syn::ext::IdentExt;
use syn::{Attribute, Item};

// An attribute macro can generate or rename tests. Only enumerate ordinary
// functions in closed modules; a partial list would turn --exact into a skip.
fn ordinary(attributes: &[Attribute]) -> bool {
    attributes.iter().all(|attr| {
        ["test", "cfg", "ignore", "should_panic", "allow", "doc"]
            .iter()
            .any(|name| attr.path().is_ident(name))
    })
}

pub(super) fn record_names(parsed: &mut super::Parsed, file: &syn::File) {
    if parsed.has_test_functions || !parsed.inline.is_empty() {
        parsed.test_names = names(file);
    }
}

fn names(file: &syn::File) -> Option<Vec<String>> {
    let mut names = Vec::new();
    if !ordinary(&file.attrs) {
        return None;
    }
    collect(&file.items, "", &mut names)?;
    names.sort_unstable();
    names.dedup();
    Some(names)
}

fn collect(items: &[Item], prefix: &str, names: &mut Vec<String>) -> Option<()> {
    for item in items {
        match item {
            Item::Fn(f) if ordinary(&f.attrs) => {
                if f.attrs.iter().any(|attr| attr.path().is_ident("test")) {
                    // Rustc may drop or retain r# depending on the identifier and edition.
                    if f.sig.ident != f.sig.ident.unraw() {
                        return None;
                    }
                    names.push(format!("{prefix}{}", f.sig.ident));
                }
            }
            Item::Mod(m) if m.ident == m.ident.unraw() && ordinary(&m.attrs) => {
                let (_, children) = m.content.as_ref()?;
                collect(children, &format!("{prefix}{}::", m.ident), names)?;
            }
            Item::Use(u) if ordinary(&u.attrs) => {}
            _ => return None,
        }
    }
    Some(())
}

pub(super) fn record_function(parsed: &mut super::Parsed, function: &syn::ItemFn) {
    let mut attributes = function.attrs.iter();
    let test = attributes.any(|a| a.path().segments.last().is_some_and(|s| s.ident == "test"));
    let top_level = parsed.test_module_depth == 0 && parsed.block.is_none();
    parsed.has_test_functions |= top_level && test;
}
