use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use syn::visit::{self, Visit};
use syn::{Expr, ExprMethodCall, UseTree};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RocketMountPrefix {
    Literal(String),
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RocketMountTargets {
    Handlers(Vec<Vec<String>>),
    Unreadable,
}

#[derive(Clone, Debug)]
pub(super) struct RocketMount {
    pub(super) prefix: RocketMountPrefix,
    pub(super) targets: RocketMountTargets,
    pub(super) line: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RustFileHttpSummary {
    pub(super) attr_routes: HashMap<String, Vec<NativeRouteFact>>,
    pub(super) use_aliases: HashMap<String, Vec<String>>,
    pub(super) mounts: Vec<RocketMount>,
}

impl RustFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.attr_routes.is_empty() && self.mounts.is_empty() && self.use_aliases.is_empty()
    }
}

pub(super) fn extract_summary(
    parsed: &syn::File,
    attr_routes: HashMap<String, Vec<NativeRouteFact>>,
) -> RustFileHttpSummary {
    let mut visitor = MountVisitor::default();
    visitor.visit_file(parsed);
    RustFileHttpSummary {
        attr_routes,
        use_aliases: visitor.use_aliases,
        mounts: visitor.mounts,
    }
}

#[derive(Default)]
struct MountVisitor {
    use_aliases: HashMap<String, Vec<String>>,
    mounts: Vec<RocketMount>,
}

impl<'ast> Visit<'ast> for MountVisitor {
    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        collect_use_aliases(&item.tree, &mut Vec::new(), &mut self.use_aliases);
        visit::visit_item_use(self, item);
    }

    fn visit_expr_method_call(&mut self, mc: &'ast ExprMethodCall) {
        if mc.method == "mount" && is_rocket_mount(mc) {
            let prefix = match mc.args.first().and_then(super::eval_helpers::lit_str) {
                Some(p) if p.starts_with('/') => RocketMountPrefix::Literal(p),
                _ => RocketMountPrefix::Unreadable,
            };
            let targets = match mc.args.get(1) {
                Some(Expr::Macro(mac)) => route_macro_segments(mac)
                    .map_or(RocketMountTargets::Unreadable, RocketMountTargets::Handlers),
                _ => RocketMountTargets::Unreadable,
            };
            self.mounts.push(RocketMount {
                prefix,
                targets,
                line: mc.method.span().start().line,
            });
        }
        visit::visit_expr_method_call(self, mc);
    }
}

fn is_rocket_mount(mc: &ExprMethodCall) -> bool {
    if matches!(
        mc.args.get(1),
        Some(Expr::Macro(mac)) if mac.mac.path.segments.last().is_some_and(|s| s.ident == "routes")
    ) {
        return true;
    }
    let mut cur: &Expr = &mc.receiver;
    loop {
        match cur {
            Expr::MethodCall(inner) if inner.method == "mount" => return true,
            Expr::MethodCall(inner) => cur = &inner.receiver,
            Expr::Call(call) => {
                if let Expr::Path(p) = call.func.as_ref() {
                    let segs: Vec<_> = p
                        .path
                        .segments
                        .iter()
                        .map(|s| s.ident.to_string())
                        .collect();
                    return matches!(
                        segs.iter()
                            .map(String::as_str)
                            .collect::<Vec<_>>()
                            .as_slice(),
                        ["rocket", "build"] | ["rocket", "custom"]
                    );
                }
                return false;
            }
            Expr::Paren(p) => cur = &p.expr,
            _ => return false,
        }
    }
}

fn route_macro_segments(mac: &syn::ExprMacro) -> Option<Vec<Vec<String>>> {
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

fn collect_use_aliases(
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

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "link_tests.rs"]
mod tests;
