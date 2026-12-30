use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use syn::visit::{self, Visit};
use syn::{ExprMacro, UseTree};

pub(super) type ScopedUseAliases = HashMap<Vec<String>, HashMap<String, Vec<String>>>;

#[derive(Clone, Copy)]
pub(super) struct EvalCtx<'a> {
    pub(super) attrs: &'a HashMap<String, Vec<NativeRouteFact>>,
    pub(super) helpers: &'a HashMap<String, Vec<NativeRouteFact>>,
    pub(super) use_aliases: &'a ScopedUseAliases,
    pub(super) mod_prefix: &'a [String],
}

impl<'a> EvalCtx<'a> {
    pub(super) fn resolve_attr(&self, segs: &[String]) -> Option<String> {
        resolve_local_key(segs, self.mod_prefix, self.use_aliases, self.attrs)
    }

    pub(super) fn resolve_helper(&self, segs: &[String]) -> Option<String> {
        resolve_local_key(segs, self.mod_prefix, self.use_aliases, self.helpers)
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

pub(super) fn expand_use_alias(
    segs: &[String],
    aliases: Option<&HashMap<String, Vec<String>>>,
) -> (Vec<String>, bool) {
    let Some(aliases) = aliases else {
        return (segs.to_vec(), false);
    };
    let mut cur = segs.to_vec();
    let mut from_use = false;
    for _ in 0..2 {
        let Some(first) = cur.first() else {
            break;
        };
        let Some(expanded) = aliases.get(first) else {
            break;
        };
        if expanded.first() == Some(first) && expanded.len() == 1 {
            break;
        }
        let mut next = expanded.clone();
        next.extend_from_slice(&cur[1..]);
        cur = next;
        from_use = true;
    }
    (cur, from_use)
}

pub(super) fn resolve_local_key<V>(
    segs: &[String],
    mod_prefix: &[String],
    use_aliases: &ScopedUseAliases,
    table: &HashMap<String, V>,
) -> Option<String> {
    if segs.is_empty() {
        return None;
    }
    let (expanded, from_use) = expand_use_alias(segs, use_aliases.get(mod_prefix));
    let first = expanded.first()?.as_str();
    match first {
        "crate" => {
            let key = expanded[1..].join("::");
            (!key.is_empty() && table.contains_key(&key)).then_some(key)
        }
        "super" => {
            let mut base = mod_prefix.to_vec();
            let mut idx = 0;
            while expanded.get(idx).map(String::as_str) == Some("super") {
                base.pop()?;
                idx += 1;
            }
            base.extend_from_slice(&expanded[idx..]);
            let key = base.join("::");
            (!key.is_empty() && table.contains_key(&key)).then_some(key)
        }
        "self" => {
            let mut base = mod_prefix.to_vec();
            base.extend_from_slice(&expanded[1..]);
            let key = base.join("::");
            (!key.is_empty() && table.contains_key(&key)).then_some(key)
        }
        _ => {
            if !mod_prefix.is_empty() {
                let mut scoped = mod_prefix.to_vec();
                scoped.extend_from_slice(&expanded);
                let scoped_key = scoped.join("::");
                if table.contains_key(&scoped_key) {
                    return Some(scoped_key);
                }
            }
            let raw_key = expanded.join("::");
            if (mod_prefix.is_empty() || from_use) && table.contains_key(&raw_key) {
                return Some(raw_key);
            }
            None
        }
    }
}

pub(super) fn collect_scoped_use_aliases(parsed: &syn::File) -> ScopedUseAliases {
    let mut visitor = UseVisitor::default();
    visitor.visit_file(parsed);
    visitor.aliases
}

#[derive(Default)]
struct UseVisitor {
    mod_stack: Vec<String>,
    aliases: ScopedUseAliases,
}

impl<'ast> Visit<'ast> for UseVisitor {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if item.content.is_some() {
            self.mod_stack.push(item.ident.to_string());
            visit::visit_item_mod(self, item);
            self.mod_stack.pop();
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let map = self.aliases.entry(self.mod_stack.clone()).or_default();
        collect_use_aliases(&item.tree, &mut Vec::new(), map);
        visit::visit_item_use(self, item);
    }
}

pub(super) fn collect_use_aliases(
    tree: &UseTree,
    prefix: &mut Vec<String>,
    out: &mut HashMap<String, Vec<String>>,
) {
    match tree {
        UseTree::Path(p) => {
            prefix.push(p.ident.to_string());
            collect_use_aliases(&p.tree, prefix, out);
            prefix.pop();
        }
        UseTree::Name(n) => {
            if n.ident != "self" {
                let mut full = prefix.clone();
                full.push(n.ident.to_string());
                out.insert(n.ident.to_string(), full);
            }
        }
        UseTree::Rename(r) => {
            let mut full = prefix.clone();
            if r.ident != "self" {
                full.push(r.ident.to_string());
            }
            out.insert(r.rename.to_string(), full);
        }
        UseTree::Group(g) => {
            for item in &g.items {
                collect_use_aliases(item, prefix, out);
            }
        }
        UseTree::Glob(_) => {}
    }
}
