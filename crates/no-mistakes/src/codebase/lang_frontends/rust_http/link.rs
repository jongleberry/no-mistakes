use super::imports::{collect_use_aliases, Imports, Lookup, ScopedUseAliases};
use super::resolve::route_macro_segments;
use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::PathBuf;
use syn::visit::{self, Visit};
use syn::{Expr, ExprMethodCall};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RouteMountPrefix {
    Literal(String),
    Unreadable,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum RouteMountTargets {
    Handlers(Vec<Vec<String>>),
    Service(Vec<String>),
    Unreadable,
}

#[derive(Clone, Debug)]
pub(super) struct RouteMount {
    pub(super) prefix: RouteMountPrefix,
    pub(super) targets: RouteMountTargets,
    pub(super) line: usize,
    pub(super) block: Option<Imports>,
    pub(super) inline_mod: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RustFileHttpSummary {
    pub(super) attr_routes: HashMap<String, Vec<NativeRouteFact>>,
    pub(super) module: Vec<String>,
    pub(super) gaps: BTreeSet<(usize, String)>,
    pub(super) scoped_use_aliases: ScopedUseAliases,
    pub(super) mounts: Vec<RouteMount>,
}

impl RustFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.attr_routes.is_empty()
            && self.mounts.is_empty()
            && self.gaps.is_empty()
            && self.scoped_use_aliases.is_empty()
    }
}

pub(super) fn extract_summary(
    parsed: &syn::File,
    attr_routes: HashMap<String, Vec<NativeRouteFact>>,
    module: Option<&str>,
) -> RustFileHttpSummary {
    let module: Vec<_> = module
        .into_iter()
        .flat_map(|m| m.split('.'))
        .map(str::to_owned)
        .collect();
    let mut visitor = MountVisitor {
        mod_stack: module.clone(),
        ..Default::default()
    };
    visitor.collect_scope(&parsed.items);
    visitor.visit_file(parsed);
    RustFileHttpSummary {
        attr_routes,
        module,
        gaps: BTreeSet::new(),
        scoped_use_aliases: visitor.scoped_use_aliases,
        mounts: visitor.mounts,
    }
}

#[derive(Default)]
struct MountVisitor {
    route_lists: HashMap<(usize, usize), Vec<Vec<String>>>,
    mod_stack: Vec<String>,
    block: Option<Imports>,
    scoped_use_aliases: ScopedUseAliases,
    mounts: Vec<RouteMount>,
}

impl MountVisitor {
    fn collect_scope(&mut self, items: &[syn::Item]) {
        for item in items {
            if let syn::Item::Use(item) = item {
                let map = self
                    .scoped_use_aliases
                    .entry(self.mod_stack.clone())
                    .or_default();
                collect_use_aliases(&item.tree, &mut Vec::new(), map);
            }
        }
    }
}

impl<'ast> Visit<'ast> for MountVisitor {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if let Some((_, items)) = &item.content {
            self.mod_stack.push(item.ident.to_string());
            self.collect_scope(items);
            visit::visit_item_mod(self, item);
            self.mod_stack.pop();
        }
    }

    fn visit_block(&mut self, block: &'ast syn::Block) {
        self.collect_route_lists(block);
        let empty = Imports::default();
        let parent = self
            .block
            .as_ref()
            .or_else(|| self.scoped_use_aliases.get(&self.mod_stack))
            .unwrap_or(&empty);
        if let Some(imports) = parent.with_block(block) {
            let old = self.block.replace(imports);
            visit::visit_block(self, block);
            self.block = old;
        } else {
            visit::visit_block(self, block);
        }
    }

    fn visit_expr_method_call(&mut self, mc: &'ast ExprMethodCall) {
        if mc.method == "mount" && is_rocket_mount(mc) {
            let prefix = match mc.args.first().and_then(super::eval_helpers::lit_str) {
                Some(p) if p.starts_with('/') => RouteMountPrefix::Literal(p),
                _ => RouteMountPrefix::Unreadable,
            };
            let targets = match mc.args.get(1) {
                Some(Expr::Macro(mac)) => route_macro_segments(mac)
                    .map_or(RouteMountTargets::Unreadable, RouteMountTargets::Handlers),
                _ => {
                    let pos = mc.method.span().start();
                    self.route_lists
                        .remove(&(pos.line, pos.column))
                        .map_or(RouteMountTargets::Unreadable, RouteMountTargets::Handlers)
                }
            };
            self.mounts.push(RouteMount {
                prefix,
                targets,
                line: mc.method.span().start().line,
                inline_mod: self.mod_stack.clone(),
                block: self.block.clone(),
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
    while let Expr::MethodCall(inner) = cur {
        if inner.method == "mount" {
            return true;
        }
        cur = &inner.receiver;
    }
    let Expr::Call(call) = cur else { return false };
    let Expr::Path(p) = call.func.as_ref() else {
        return false;
    };
    let mut segs = p.path.segments.iter().map(|s| &s.ident);
    matches!(segs.next(), Some(id) if id == "rocket")
        && matches!(segs.next(), Some(id) if id == "build" || id == "custom")
        && segs.next().is_none()
}

include!("route_lists.rs");
include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "link_tests.rs"]
mod tests;
