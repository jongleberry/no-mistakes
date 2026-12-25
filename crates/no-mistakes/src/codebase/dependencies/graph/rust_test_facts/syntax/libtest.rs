use syn::ext::IdentExt;
use syn::{Attribute, Item, Meta};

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
    parsed.may_hold_tests = file.items.iter().any(may_hold_tests);
    if parsed.has_test_functions || !parsed.inline.is_empty() {
        parsed.test_names = names(file);
    }
}

/// Whether `item` can give the test harness a test. An attribute macro such as
/// `#[rstest]` and a macro call can, so only what the compiler defines cannot.
fn may_hold_tests(item: &Item) -> bool {
    match item {
        Item::Fn(f) => !make_no_test(&f.attrs),
        Item::Impl(i) => !make_no_test(&i.attrs),
        Item::Mod(m) => {
            let items = m.content.iter().flat_map(|(_, items)| items);
            // A module in a file of its own is judged there.
            m.content.is_some() && !make_no_test(&m.attrs) || items.into_iter().any(may_hold_tests)
        }
        // An included file is judged on its own too.
        Item::Macro(m) => !["macro_rules", "include"]
            .iter()
            .any(|name| m.mac.path.is_ident(name)),
        Item::Verbatim(_) => true,
        _ => false,
    }
}

fn make_no_test(attributes: &[Attribute]) -> bool {
    attributes
        .iter()
        .all(|attribute| makes_no_test(&attribute.meta))
}

fn makes_no_test(meta: &Meta) -> bool {
    const BUILT_IN: [&str; 23] = [
        "allow",
        "automatically_derived",
        "cfg",
        "cold",
        "coverage",
        "deny",
        "deprecated",
        "doc",
        "expect",
        "export_name",
        "forbid",
        "inline",
        "instruction_set",
        "link_section",
        "macro_use",
        "must_use",
        "naked",
        "no_mangle",
        "path",
        "target_feature",
        "track_caller",
        // As in `unsafe(no_mangle)`. It takes only attributes of the compiler.
        "unsafe",
        "warn",
    ];
    // The compiler leaves the attributes of these tools alone.
    const TOOLS: [&str; 5] = ["clippy", "diagnostic", "miri", "rust_analyzer", "rustfmt"];
    let path = meta.path();
    if path.is_ident("cfg_attr") {
        // One it adds can still make a test, as `cfg_attr(unix, test)` does.
        return super::module_attributes::emitted(meta)
            .is_some_and(|added| added.iter().all(makes_no_test));
    }
    let tool = path.segments.first().filter(|_| path.segments.len() > 1);
    tool.is_some_and(|tool| TOOLS.iter().any(|name| tool.ident == name))
        || BUILT_IN.iter().any(|name| path.is_ident(name))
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
