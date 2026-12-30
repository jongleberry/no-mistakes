use super::resolve::{collect_use_aliases, route_macro_segments, ScopedUseAliases};
use crate::codebase::lang_frontends::facts::LangFactMap;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use syn::visit::{self, Visit};
use syn::{Expr, ExprMethodCall};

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
    pub(super) inline_mod: Vec<String>,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct RustFileHttpSummary {
    pub(super) attr_routes: HashMap<String, Vec<NativeRouteFact>>,
    pub(super) use_aliases: HashMap<String, Vec<String>>,
    pub(super) scoped_use_aliases: ScopedUseAliases,
    pub(super) mounts: Vec<RocketMount>,
}

impl RustFileHttpSummary {
    pub(crate) fn is_empty(&self) -> bool {
        self.attr_routes.is_empty()
            && self.mounts.is_empty()
            && self.use_aliases.is_empty()
            && self.scoped_use_aliases.is_empty()
    }
}

pub(super) fn extract_summary(
    parsed: &syn::File,
    attr_routes: HashMap<String, Vec<NativeRouteFact>>,
) -> RustFileHttpSummary {
    let mut visitor = MountVisitor::default();
    visitor.visit_file(parsed);
    let use_aliases = visitor
        .scoped_use_aliases
        .get(&Vec::new())
        .cloned()
        .unwrap_or_default();
    RustFileHttpSummary {
        attr_routes,
        use_aliases,
        scoped_use_aliases: visitor.scoped_use_aliases,
        mounts: visitor.mounts,
    }
}

#[derive(Default)]
struct MountVisitor {
    mod_stack: Vec<String>,
    scoped_use_aliases: ScopedUseAliases,
    mounts: Vec<RocketMount>,
}

impl<'ast> Visit<'ast> for MountVisitor {
    fn visit_item_mod(&mut self, item: &'ast syn::ItemMod) {
        if item.content.is_some() {
            self.mod_stack.push(item.ident.to_string());
            visit::visit_item_mod(self, item);
            self.mod_stack.pop();
        }
    }

    fn visit_item_use(&mut self, item: &'ast syn::ItemUse) {
        let map = self
            .scoped_use_aliases
            .entry(self.mod_stack.clone())
            .or_default();
        collect_use_aliases(&item.tree, &mut Vec::new(), map);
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
                inline_mod: self.mod_stack.clone(),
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

include!("link_resolve.rs");

#[cfg(all(test, any(nm_shard_all, nm_shard_0)))]
#[path = "link_tests.rs"]
mod tests;
