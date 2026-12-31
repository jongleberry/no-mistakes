use super::constructors::{imports_net_http, imports_router_framework, is_router_framework_alias};
use super::env::{
    eval_receiver, first_expression, is_router_type, seed_params, ReturnedKind, RouterCallRef,
    RouterState,
};
use super::fields::extract_receiver_type;
use super::mount_call::unwrap_parens;
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum LocalReturn {
    NotRouter,
    RouterKnown(String),
    RouterUnknown,
}

pub(super) type LocalReturnMap = HashMap<(Option<String>, String), LocalReturn>;

type DeclMap<'a> = HashMap<(Option<String>, String), (bool, Node<'a>, Node<'a>)>;

pub(super) fn first_named_result(func: Node<'_>, source: &str) -> Option<String> {
    let result = func.child_by_field_name("result")?;
    if result.kind() != "parameter_list" {
        return None;
    }
    let param = result
        .named_children(&mut result.walk())
        .find(|n| n.kind() == "parameter_declaration")?;
    let name = source.get(param.child_by_field_name("name")?.byte_range())?;
    (!name.is_empty() && name != "_").then(|| name.to_owned())
}

pub(super) fn result_returns_router(func: Node<'_>, source: &str) -> bool {
    let Some(result) = func.child_by_field_name("result") else {
        return false;
    };
    if result.kind() == "parameter_list" {
        let mut cursor = result.walk();
        return result
            .named_children(&mut cursor)
            .find(|n| n.kind() == "parameter_declaration")
            .and_then(|p| p.child_by_field_name("type"))
            .and_then(|t| source.get(t.byte_range()))
            .is_some_and(is_router_type);
    }
    source.get(result.byte_range()).is_some_and(is_router_type)
}

pub(super) fn collect_local_returns(root: Node<'_>, source: &str) -> LocalReturnMap {
    let mut decls = DeclMap::new();
    let mut cursor = root.walk();
    for child in root.named_children(&mut cursor) {
        if !matches!(child.kind(), "function_declaration" | "method_declaration") {
            continue;
        }
        let (Some(name), Some(body)) = (
            child
                .child_by_field_name("name")
                .and_then(|n| source.get(n.byte_range())),
            child.child_by_field_name("body"),
        ) else {
            continue;
        };
        let recv = (child.kind() == "method_declaration")
            .then(|| extract_receiver_type(child, source))
            .flatten();
        let returns_router = result_returns_router(child, source);
        decls.insert((recv, name.to_owned()), (returns_router, body, child));
    }
    let mut out = LocalReturnMap::new();
    for (key, &(returns_router, _, _)) in &decls {
        let ret = if !returns_router {
            LocalReturn::NotRouter
        } else {
            let mut active = HashSet::new();
            match infer_return_prefix(key, &decls, source, 0, &mut active) {
                Some(prefix) => LocalReturn::RouterKnown(prefix),
                None => LocalReturn::RouterUnknown,
            }
        };
        out.insert(key.clone(), ret);
    }
    out
}

pub(super) fn resolve_returned(
    expr: Node<'_>,
    call_ref: RouterCallRef,
    source: &str,
    local_returns: &LocalReturnMap,
) -> RouterState {
    if let Some(pkg) = call_ref.pkg.as_deref() {
        let kind = if is_router_framework_alias(expr, source, pkg) {
            ReturnedKind::UnknownFramework
        } else {
            ReturnedKind::External
        };
        return RouterState::Returned(call_ref, kind);
    }
    let key = (call_ref.receiver_type.clone(), call_ref.name.clone());
    if let Some(ret) = local_returns.get(&key) {
        return match ret {
            LocalReturn::NotRouter => RouterState::NotRouter,
            LocalReturn::RouterKnown(p) => {
                RouterState::Returned(call_ref, ReturnedKind::Known(p.clone()))
            }
            LocalReturn::RouterUnknown => {
                RouterState::Returned(call_ref, ReturnedKind::UnknownFramework)
            }
        };
    }
    let kind = if imports_router_framework(expr, source) {
        ReturnedKind::UnknownFramework
    } else if imports_net_http(expr, source) {
        ReturnedKind::UnknownNetHttp
    } else {
        ReturnedKind::External
    };
    RouterState::Returned(call_ref, kind)
}

include!("returns_scan.rs");
