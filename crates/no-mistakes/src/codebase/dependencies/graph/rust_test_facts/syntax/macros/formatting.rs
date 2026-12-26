use syn::{ext::IdentExt, punctuated::Punctuated, Meta, Token};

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
        .filter(|name| matches!(name.as_str(), "std" | "core"))
}
