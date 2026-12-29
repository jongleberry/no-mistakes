use super::env::{eval_receiver, string_literal, GoHelper, RouterState};
use super::walk::visit_node;
use crate::codebase::lang_frontends::http_evidence::{join_route_prefix, NativeRouteFact};
use std::collections::{HashMap, HashSet};
use tree_sitter::Node;

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_mount(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    helpers: &HashMap<String, GoHelper<'_>>,
    env: &mut HashMap<String, RouterState>,
    depth: usize,
    mounted: &mut HashSet<String>,
    owners: &mut Vec<Option<String>>,
    out: &mut Vec<NativeRouteFact>,
) {
    let (parent, Some(prefix), Some(sub)) = (
        eval_receiver(recv, source, env),
        args.first().and_then(|a| string_literal(*a, source)),
        args.get(1),
    ) else {
        return;
    };
    if !prefix.starts_with('/') {
        return;
    }
    let child = parent.nested(&prefix);
    let (RouterState::Prefix(full_prefix) | RouterState::PartialGroup(full_prefix)) = &child else {
        return;
    };
    if sub.kind() == "identifier" {
        let Some(sub_name) = source.get(sub.byte_range()) else {
            return;
        };
        env.insert(sub_name.to_owned(), child.clone());
        for (route, route_owner) in out.iter_mut().zip(owners.iter_mut()) {
            if route_owner.as_deref() == Some(sub_name) {
                route.path = join_route_prefix(full_prefix, &route.path);
                *route_owner = owner.clone();
            }
        }
        return;
    }
    if sub.kind() != "call_expression" {
        return;
    }
    let callee = sub
        .child_by_field_name("function")
        .and_then(|f| source.get(f.byte_range()))
        .unwrap_or("");
    let Some(helper) = helpers.get(callee).filter(|h| h.returns_router) else {
        return;
    };
    mounted.insert(callee.to_string());
    let (mut sub_out, mut sub_owners, mut sub_env) = (Vec::new(), Vec::new(), HashMap::new());
    visit_node(
        helper.body,
        source,
        helpers,
        &mut sub_env,
        depth + 1,
        mounted,
        &mut sub_owners,
        &mut sub_out,
    );
    for mut r in sub_out {
        r.path = join_route_prefix(full_prefix, &r.path);
        out.push(r);
        owners.push(owner.clone());
    }
}
