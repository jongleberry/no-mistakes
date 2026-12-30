use super::imports::{Imports, Lookup, ScopedUseAliases};
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use syn::ExprMacro;

#[derive(Clone, Copy)]
pub(super) struct EvalCtx<'a> {
    pub(super) services: Option<&'a std::cell::RefCell<HashMap<String, super::link::RouteMount>>>,
    pub(super) attrs: &'a HashMap<String, Vec<NativeRouteFact>>,
    pub(super) helpers: &'a HashMap<String, Vec<NativeRouteFact>>,
    pub(super) use_aliases: &'a ScopedUseAliases,
    pub(super) block: Option<&'a Imports>,
    pub(super) module: &'a [String],
    pub(super) gaps: &'a std::cell::RefCell<std::collections::BTreeSet<(usize, String)>>,
    pub(super) line: usize,
    pub(super) mod_prefix: &'a [String],
}

impl EvalCtx<'_> {
    pub(super) fn resolve_attr(&self, segs: &[String]) -> Option<String> {
        self.resolve_local_key(segs, self.attrs)
    }

    pub(super) fn resolve_helper(&self, segs: &[String]) -> Option<String> {
        self.resolve_local_key(segs, self.helpers)
    }
}

pub(super) fn path_segments(path: &syn::Path) -> Vec<String> {
    path.segments.iter().map(|s| s.ident.to_string()).collect()
}

pub(super) fn route_macro_segments(mac: &ExprMacro) -> Option<Vec<Vec<String>>> {
    if !mac
        .mac
        .path
        .segments
        .last()
        .is_some_and(|s| s.ident == "routes")
    {
        return None;
    }
    let tokens = mac.mac.tokens.to_string();
    let handlers: Vec<Vec<String>> = tokens
        .split(',')
        .map(str::trim)
        .filter(|part| !part.is_empty())
        .map(|part| {
            part.split("::")
                .map(|seg| seg.trim().to_string())
                .filter(|seg| !seg.is_empty())
                .collect()
        })
        .filter(|segs: &Vec<String>| !segs.is_empty())
        .collect();
    (!handlers.is_empty()).then_some(handlers)
}

impl EvalCtx<'_> {
    fn resolve_local_key<V>(&self, segs: &[String], table: &HashMap<String, V>) -> Option<String> {
        let lookup = Lookup {
            scopes: self.use_aliases,
            scope: self.mod_prefix,
            block: self.block,
        };
        lookup
            .resolve(segs, |full| {
                let key = full.strip_prefix(self.module)?.join("::");
                table.contains_key(&key).then_some(key)
            })
            .unwrap_or_else(|()| {
                self.gaps.borrow_mut().insert((
                    self.line,
                    format!(
                        "Cannot uniquely resolve Rust route name `{}` through glob imports.",
                        segs.join("::")
                    ),
                ));
                None
            })
    }
}
