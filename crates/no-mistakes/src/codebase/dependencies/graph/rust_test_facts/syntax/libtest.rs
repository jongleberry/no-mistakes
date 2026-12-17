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

pub(super) fn names(file: &syn::File) -> Option<Vec<String>> {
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
                    names.push(format!("{prefix}{}", f.sig.ident));
                }
            }
            Item::Mod(m) if ordinary(&m.attrs) => {
                let (_, children) = m.content.as_ref()?;
                collect(children, &format!("{prefix}{}::", m.ident), names)?;
            }
            Item::Use(u) if ordinary(&u.attrs) => {}
            _ => return None,
        }
    }
    Some(())
}
