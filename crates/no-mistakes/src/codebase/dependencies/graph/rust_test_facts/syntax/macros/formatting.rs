use super::origins::{ASSERTIONS, ERRORS};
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

fn tracked() -> impl Iterator<Item = &'static str> {
    FORMATTING.iter().chain(ASSERTIONS).chain(ERRORS).copied()
}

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
                definitions.extend(tracked().map(str::to_owned));
                return;
            };
            let name = name.unraw().to_string();
            if tracked().any(|n| n == name) {
                definitions.push(name);
            }
        }
    } else {
        definitions.extend(tracked().map(str::to_owned));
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

#[derive(Default)]
pub(in super::super::super) struct Dispatch {
    pub(in super::super::super) implicit_argument: bool,
    pub(in super::super::super) writer: bool,
    pub(in super::super::super) formatter: bool,
    pub(in super::super::super) write_line: Option<usize>,
    pub(in super::super::super) format_line: Option<usize>,
}

impl Dispatch {
    pub(in super::super) fn method(&mut self, sig: &syn::Signature) {
        if sig.receiver().is_none() {
            return;
        }
        let name = sig.ident.unraw().to_string();
        // Coercing a function argument, invoking a callable, testing a
        // condition or dropping a temporary may run code absent from the AST.
        self.implicit_argument |= matches!(
            name.as_str(),
            "deref" | "deref_mut" | "not" | "drop" | "call" | "call_mut" | "call_once"
        );
        // Default write_fmt methods delegate to lower-level writes.
        match name.as_str() {
            "deref" | "deref_mut" | "write_fmt" | "write_str" | "write_char" | "write"
            | "write_all" => self.writer = true,
            "fmt" => self.formatter = true,
            _ => {}
        }
    }

    pub(super) fn call<'a>(
        &mut self,
        name: &syn::Ident,
        mut args: impl Iterator<Item = &'a syn::Expr>,
    ) {
        if *name == "format" || !FORMATTING.iter().any(|&known| *name == known) {
            return;
        }
        let line = name.span().start().line;
        if *name == "write" || *name == "writeln" {
            self.write_line.get_or_insert(line);
            args.next();
        }
        self.message(line, args);
    }

    pub(super) fn message<'a>(
        &mut self,
        line: usize,
        mut args: impl Iterator<Item = &'a syn::Expr>,
    ) {
        let Some(message) = args.next() else { return };
        // A lone literal can still capture a value from the surrounding scope.
        let plain = matches!(message, syn::Expr::Lit(syn::ExprLit {lit: syn::Lit::Str(s), ..}) if !s.value().contains('{'));
        if !plain || args.next().is_some() {
            self.format_line.get_or_insert(line);
        }
    }
}
