use super::parse::{ParsedRustFile, RustIdentRef, RustPathRef};
use super::parse_attrs::is_test_item;
use proc_macro2::{TokenStream, TokenTree};
use syn::punctuated::Punctuated;
use syn::token::Comma;
use syn::{Fields, FnArg, ForeignItem, Item, Pat};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(super) struct RustNs(u8);

impl RustNs {
    pub(super) const NONE: Self = Self(0);
    pub(super) const TYPE: Self = Self(1);
    pub(super) const VALUE: Self = Self(2);
    pub(super) const BOTH: Self = Self(3);

    pub(super) const fn contains(self, other: Self) -> bool { (self.0 & other.0) == other.0 }
    pub(super) const fn intersects(self, other: Self) -> bool { (self.0 & other.0) != 0 }
    pub(super) const fn without(self, other: Self) -> Self { Self(self.0 & !other.0) }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum LocalShadow {
    None,
    /// Bound by a plain `Pat::Ident` (no `ref`, `mut`, or `@`): shadows only when no const,
    /// static, unit/tuple struct, external `use`, or unresolved glob could match that name.
    PlainPat,
    /// Bound with `ref`, `mut`, or `@`: always binds a new local in `VALUE`.
    Definite,
}

pub(super) fn struct_ns(fields: &Fields) -> RustNs {
    match fields {
        Fields::Named(_) => RustNs::TYPE,
        Fields::Unnamed(_) | Fields::Unit => RustNs::BOTH,
    }
}

pub(super) fn struct_is_pat_value(fields: &Fields) -> bool {
    matches!(fields, Fields::Unnamed(_) | Fields::Unit)
}

pub(super) fn is_plain_pat_ident(p: &syn::PatIdent) -> bool {
    p.by_ref.is_none() && p.mutability.is_none() && p.subpat.is_none() && p.ident != "_"
}

pub(super) fn collect_pat_bindings(pat: &Pat, out: &mut Vec<(String, bool)>) {
    match pat {
        Pat::Guard(p) => collect_pat_bindings(&p.pat, out),
        Pat::Ident(p) => {
            let name = p.ident.to_string();
            if name != "_" {
                let definite = p.by_ref.is_some() || p.mutability.is_some() || p.subpat.is_some();
                out.push((name, definite));
            }
            if let Some((_, sub)) = &p.subpat {
                collect_pat_bindings(sub, out);
            }
        }
        Pat::Or(p) => p.cases.iter().for_each(|c| collect_pat_bindings(c, out)),
        Pat::Paren(p) => collect_pat_bindings(&p.pat, out),
        Pat::Reference(p) => collect_pat_bindings(&p.pat, out),
        Pat::Slice(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::Struct(p) => p.fields.iter().for_each(|f| collect_pat_bindings(&f.pat, out)),
        Pat::Tuple(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::TupleStruct(p) => p.elems.iter().for_each(|e| collect_pat_bindings(e, out)),
        Pat::Type(p) => collect_pat_bindings(&p.pat, out),
        Pat::Const(_) | Pat::Lit(_) | Pat::Macro(_) | Pat::Path(_) | Pat::Range(_) | Pat::Rest(_) | Pat::Verbatim(_) | Pat::Wild(_) => {}
        // `syn::Pat` is `#[non_exhaustive]`; all syn 3 variants are listed explicitly above.
        _ => {}
    }
}

pub(super) fn collect_fn_arg_bindings(inputs: &Punctuated<FnArg, Comma>, out: &mut Vec<(String, bool)>) {
    for arg in inputs {
        if let FnArg::Typed(pt) = arg {
            collect_pat_bindings(&pt.pat, out);
        }
    }
}

pub(super) fn item_binding_names(item: &Item) -> Vec<(String, RustNs, bool)> {
    match item {
        Item::Fn(it) => vec![(it.sig.ident.to_string(), RustNs::VALUE, false)],
        Item::Struct(it) => vec![(it.ident.to_string(), struct_ns(&it.fields), struct_is_pat_value(&it.fields))],
        Item::Enum(it) => vec![(it.ident.to_string(), RustNs::TYPE, false)],
        Item::Trait(it) => vec![(it.ident.to_string(), RustNs::TYPE, false)],
        Item::Type(it) => vec![(it.ident.to_string(), RustNs::TYPE, false)],
        Item::Const(it) => vec![(it.ident.to_string(), RustNs::VALUE, true)],
        Item::Static(it) => vec![(it.ident.to_string(), RustNs::VALUE, true)],
        Item::Union(it) => vec![(it.ident.to_string(), RustNs::TYPE, false)],
        Item::Mod(it) => vec![(it.ident.to_string(), RustNs::TYPE, false)],
        Item::ForeignMod(it) => it
            .items
            .iter()
            .filter_map(|fi| match fi {
                ForeignItem::Fn(f) => Some((f.sig.ident.to_string(), RustNs::VALUE, false)),
                ForeignItem::Static(s) => Some((s.ident.to_string(), RustNs::VALUE, true)),
                ForeignItem::Type(t) => Some((t.ident.to_string(), RustNs::TYPE, false)),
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

pub(super) fn lookup_local_shadow(locals: &[Vec<(String, bool)>], name: &str) -> LocalShadow {
    for frame in locals.iter().rev() {
        for (n, definite) in frame.iter().rev() {
            if n == name {
                return if *definite { LocalShadow::Definite } else { LocalShadow::PlainPat };
            }
        }
    }
    LocalShadow::None
}

pub(super) fn scan_tokens(
    stream: TokenStream,
    mod_path: &[String],
    scope: &[usize],
    locals: &[Vec<(String, bool)>],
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
                    let local_shadow = lookup_local_shadow(locals, &name);
                    out.ident_refs.push(RustIdentRef {
                        mod_path: mod_path.to_vec(),
                        scope: scope.to_vec(),
                        name,
                        in_cfg_test,
                        local_shadow,
                        ns: None,
                        is_pat_ident: false,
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
