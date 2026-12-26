use syn::{ext::IdentExt, punctuated::Punctuated, Meta, Token};

pub(in super::super::super) const ROOTS: &[&str] = &["core", "std", "alloc"];

pub(in super::super::super) const FORMATTING: &[&str] = &[
    "format",
    "format_args",
    "write",
    "writeln",
    "print",
    "println",
    "eprint",
    "eprintln",
    "panic",
    "todo",
    "unimplemented",
    "unreachable",
];

// An extern crate can supply macros to every file in the target. A conditional
// import remains possible unless the list explicitly excludes the name.
pub(in super::super) fn record_imports(meta: &Meta, definitions: &mut Vec<String>) {
    let conditional = meta.path().is_ident("cfg_attr");
    if !conditional && !meta.path().is_ident("macro_use") {
        return;
    }
    let items = match meta {
        Meta::List(list) => list
            .parse_args_with(Punctuated::<Meta, Token![,]>::parse_terminated)
            .ok(),
        _ => None,
    };
    if let Some(items) = items {
        if conditional {
            for item in items.iter().skip(1) {
                record_imports(item, definitions);
            }
            return;
        }
        for item in items {
            let Some(name) = item.path().get_ident() else {
                definitions.extend(FORMATTING.iter().map(|name| name.to_string()));
                return;
            };
            let name = name.unraw().to_string();
            if FORMATTING.contains(&name.as_str()) {
                definitions.push(name);
            }
        }
    } else {
        definitions.extend(FORMATTING.iter().map(|name| name.to_string()));
    }
}

// Block-local modules live with the block's type names, separately from
// file-level inline modules and declarations with a source file.
pub(super) fn module_names(parsed: &super::Parsed) -> impl Iterator<Item = &String> {
    let local = parsed.blocks.iter().flat_map(|block| &block.type_names);
    parsed
        .modules
        .iter()
        .map(|module| &module.name)
        .chain(
            parsed
                .inline_modules
                .iter()
                .chain(local)
                .map(|(_, name)| name),
        )
        .filter(|name| ROOTS.contains(&name.as_str()))
}

// A glob can follow its call. Check the imported root against the same
// bindings, modules and Cargo aliases as an explicitly qualified invocation.
pub(super) fn check_glob_roots(parsed: &mut super::Parsed) {
    let first = parsed
        .macro_names
        .iter()
        .filter(|(name, _)| FORMATTING.contains(&name.as_str()) || ROOTS.contains(&name.as_str()))
        .map(|(_, &line)| line)
        .min();
    let Some(line) = first else { return };
    let globs = parsed
        .globs
        .iter()
        .chain(parsed.blocks.iter().flat_map(|block| &block.globs));
    for root in globs.filter_map(|glob| glob.path.segments.first()) {
        if ROOTS.contains(&root.as_str()) {
            parsed.macro_names.entry(root.clone()).or_insert(line);
        }
    }
}
