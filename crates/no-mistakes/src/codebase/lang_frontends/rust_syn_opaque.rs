use syn::{Attribute, Path};

/// Standard macros whose arguments are parsed as expressions/patterns by
/// `rust_test_facts::syntax::macros`.
pub(super) fn is_parsed_std_macro(path: &Path) -> bool {
    let mut segments = path.segments.iter();
    let Some(first) = segments.next() else {
        return false;
    };
    let name = match segments.next() {
        None if path.leading_colon.is_none() => first.ident.to_string(),
        Some(last)
            if (first.ident == "std" || first.ident == "core") && segments.next().is_none() =>
        {
            // `syntax/macros.rs` keeps qualified `format!` invocations unparsed.
            if last.ident == "format" {
                return false;
            }
            last.ident.to_string()
        }
        _ => return false,
    };
    is_parsed_std_macro_name(&name)
}

pub(super) fn is_parsed_std_macro_dotted(dotted: &str, tokens: &proc_macro2::TokenStream) -> bool {
    let name = match dotted.split_once('.') {
        Some((prefix, last)) => {
            if (prefix != "std" && prefix != "core") || last.contains('.') || last == "format" {
                return false;
            }
            last
        }
        None => dotted,
    };
    is_parsed_std_macro_name(name) && std_macro_args_parse_name(name, tokens)
}

fn is_parsed_std_macro_name(name: &str) -> bool {
    matches!(
        name,
        "assert"
            | "assert_eq"
            | "assert_ne"
            | "debug_assert"
            | "debug_assert_eq"
            | "debug_assert_ne"
            | "vec"
            | "matches"
            | "format"
            | "format_args"
            | "write"
            | "writeln"
            | "print"
            | "println"
            | "eprint"
            | "eprintln"
            | "panic"
            | "todo"
            | "unimplemented"
            | "unreachable"
            | "include"
            | "include_bytes"
            | "include_str"
    )
}

/// Built-in compiler attributes that do not expand or introduce code references.
pub(super) fn is_non_expanding_attr(attr: &Attribute) -> bool {
    let Some(ident) = attr.path().get_ident() else {
        return false;
    };
    matches!(
        ident.to_string().as_str(),
        "allow"
            | "warn"
            | "deny"
            | "forbid"
            | "expect"
            | "cfg"
            | "doc"
            | "inline"
            | "cold"
            | "must_use"
            | "deprecated"
            | "repr"
            | "non_exhaustive"
            | "no_mangle"
            | "export_name"
            | "link_name"
            | "link_section"
            | "track_caller"
            | "automatically_derived"
            | "diagnostic"
            | "path"
            | "macro_use"
            | "macro_export"
            | "test"
            | "ignore"
            | "should_panic"
            | "bench"
    )
}

pub(super) fn record_opaque_macro(
    visitor: &mut super::RefVisitor<'_, '_>,
    node: &syn::Macro,
    template: Option<usize>,
) {
    let prev = visitor.in_opaque;
    visitor.in_opaque =
        !is_parsed_std_macro(&node.path) || !std_macro_args_parse(&node.path, &node.tokens);
    visitor.record_token_idents(node.tokens.clone(), template);
    visitor.in_opaque = prev;
}

fn std_macro_args_parse(path: &Path, tokens: &proc_macro2::TokenStream) -> bool {
    let Some(last) = path.segments.last() else {
        return false;
    };
    std_macro_args_parse_name(&last.ident.to_string(), tokens)
}

fn std_macro_args_parse_name(name: &str, tokens: &proc_macro2::TokenStream) -> bool {
    use syn::parse::Parser;
    if matches!(name, "include" | "include_bytes" | "include_str") {
        return true;
    }
    if name == "matches" {
        return (|input: syn::parse::ParseStream<'_>| {
            let _: syn::Expr = input.parse()?;
            input.parse::<syn::Token![,]>()?;
            let _ = syn::Pat::parse_multi_with_leading_vert(input)?;
            if input.peek(syn::Token![if]) {
                input.parse::<syn::Token![if]>()?;
                let _: syn::Expr = input.parse()?;
            }
            let _ = input.parse::<Option<syn::Token![,]>>()?;
            Ok(())
        })
        .parse2(tokens.clone())
        .is_ok();
    }
    let exprs = syn::punctuated::Punctuated::<syn::Expr, syn::Token![,]>::parse_terminated;
    if exprs.parse2(tokens.clone()).is_ok() {
        return true;
    }
    name == "vec"
        && (|input: syn::parse::ParseStream<'_>| {
            let _: syn::Expr = input.parse()?;
            input.parse::<syn::Token![;]>()?;
            let _: syn::Expr = input.parse()?;
            Ok(())
        })
        .parse2(tokens.clone())
        .is_ok()
}

pub(super) fn record_opaque_attr(
    visitor: &mut super::RefVisitor<'_, '_>,
    node: &Attribute,
    tokens: proc_macro2::TokenStream,
) {
    let prev = visitor.in_opaque;
    visitor.in_opaque = !is_non_expanding_attr(node);
    visitor.record_token_idents(tokens, None);
    visitor.in_opaque = prev;
}

pub(super) fn is_rust_ref_opaque(visitor: &super::RefVisitor<'_, '_>) -> Vec<String> {
    let mut opaque_refs: Vec<_> = visitor.opaque_refs.iter().cloned().collect();
    opaque_refs.sort_unstable();
    opaque_refs
}

pub(super) fn record_new(references: &mut crate::fx::FxHashSet<String>, name: &str) {
    if !references.contains(name) && !super::super::is_rust_keyword_or_primitive(name) {
        references.insert(name.to_owned());
    }
}

pub(super) fn push_segment(visitor: &mut super::RefVisitor<'_, '_>, ident: &proc_macro2::Ident) {
    use std::fmt::Write;
    if !visitor.path.is_empty() {
        visitor.path.push('.');
    }
    let start = visitor.path.len();
    let _ = write!(visitor.path, "{ident}");
    let name = &visitor.path[start..];
    record_new(&mut visitor.references, name);
    if visitor.in_opaque {
        record_new(&mut visitor.opaque_refs, name);
    }
}
