use super::parse::{ParsedRustFile, RustIdentRef, RustPathRef};
use super::parse_attrs::is_test_item;
use proc_macro2::{TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::token::Comma;
use syn::{FnArg, ForeignItem, Item, Pat};

pub(super) fn collect_pat_bindings(pat: &Pat, out: &mut Vec<String>) {
    match pat {
        Pat::Ident(p) => {
            let name = p.ident.to_string();
            if name != "_" {
                out.push(name);
            }
            if let Some((_, sub)) = &p.subpat {
                collect_pat_bindings(sub, out);
            }
        }
        Pat::Tuple(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::TupleStruct(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::Struct(p) => p.fields.iter().for_each(|f| collect_pat_bindings(&f.pat, out)),
        Pat::Slice(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::Reference(p) => collect_pat_bindings(&p.pat, out),
        Pat::Type(p) => collect_pat_bindings(&p.pat, out),
        Pat::Paren(p) => collect_pat_bindings(&p.pat, out),
        Pat::Or(p) => p.cases.iter().for_each(|c| collect_pat_bindings(c, out)),
        _ => {}
    }
}

pub(super) fn collect_fn_arg_bindings(inputs: &Punctuated<FnArg, Comma>, out: &mut Vec<String>) {
    for arg in inputs {
        if let FnArg::Typed(pt) = arg {
            collect_pat_bindings(&pt.pat, out);
        }
    }
}

pub(super) fn item_binding_names(item: &Item) -> Vec<String> {
    match item {
        Item::Fn(it) => vec![it.sig.ident.to_string()],
        Item::Struct(it) => vec![it.ident.to_string()],
        Item::Enum(it) => vec![it.ident.to_string()],
        Item::Trait(it) => vec![it.ident.to_string()],
        Item::Type(it) => vec![it.ident.to_string()],
        Item::Const(it) => vec![it.ident.to_string()],
        Item::Static(it) => vec![it.ident.to_string()],
        Item::Union(it) => vec![it.ident.to_string()],
        Item::Mod(it) => vec![it.ident.to_string()],
        Item::ForeignMod(it) => it
            .items
            .iter()
            .filter_map(|fi| match fi {
                ForeignItem::Fn(f) => Some(f.sig.ident.to_string()),
                ForeignItem::Static(s) => Some(s.ident.to_string()),
                ForeignItem::Type(t) => Some(t.ident.to_string()),
                _ => None,
            })
            .collect(),
        _ => Vec::new(),
    }
}

pub(super) fn item_is_test(item: &Item) -> bool {
    let attrs = match item {
        Item::Fn(i) => &i.attrs,
        Item::Struct(i) => &i.attrs,
        Item::Enum(i) => &i.attrs,
        Item::Trait(i) => &i.attrs,
        Item::Type(i) => &i.attrs,
        Item::Const(i) => &i.attrs,
        Item::Static(i) => &i.attrs,
        Item::Union(i) => &i.attrs,
        Item::Mod(i) => &i.attrs,
        Item::ForeignMod(i) => &i.attrs,
        _ => return false,
    };
    is_test_item(attrs)
}

pub(super) fn scan_tokens(
    stream: TokenStream,
    mod_path: &[String],
    scope: &[usize],
    locals: &[Vec<String>],
    in_cfg_test: bool,
    out: &mut ParsedRustFile,
) {
    let tokens: Vec<TokenTree> = stream.into_iter().collect();
    let mut i = 0;
    while i < tokens.len() {
        match &tokens[i] {
            TokenTree::Group(g) => {
                scan_tokens(g.stream(), mod_path, scope, locals, in_cfg_test, out);
                i += 1;
            }
            TokenTree::Ident(id) => {
                let mut segs = vec![id.to_string()];
                let mut j = i + 1;
                while j + 2 < tokens.len() && is_colon(&tokens[j]) && is_colon(&tokens[j + 1]) {
                    if let TokenTree::Ident(next) = &tokens[j + 2] {
                        segs.push(next.to_string());
                        j += 3;
                    } else {
                        break;
                    }
                }
                if segs.len() >= 2 {
                    out.path_refs.push(RustPathRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        segments: segs,
                        in_cfg_test,
                    });
                } else {
                    let name = segs.remove(0);
                    let shadowed = locals.iter().any(|f| f.iter().any(|n| n == &name));
                    out.ident_refs.push(RustIdentRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        name,
                        in_cfg_test,
                        shadowed_by_local: shadowed,
                    });
                }
                i = j;
            }
            _ => i += 1,
        }
    }
}

fn is_colon(tree: &TokenTree) -> bool {
    matches!(tree, TokenTree::Punct(p) if p.as_char() == ':')
}
