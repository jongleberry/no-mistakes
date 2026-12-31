use super::env::{eval_receiver, parse_go_pattern, string_literal, ReturnedKind, RouterState};
use super::link::GoLocalGap;
use super::mount::{handler_name, join_if};
use super::walk::WalkSink;
use crate::codebase::lang_frontends::http_evidence::NativeRouteFact;
use std::collections::HashMap;
use tree_sitter::Node;

pub(super) fn save_mounted_local(owner: Option<&str>, raw: NativeRouteFact, sink: &mut WalkSink) {
    if let Some(saved) = owner.and_then(|name| sink.mounted_locals.get_mut(name)) {
        saved.push(raw);
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_net_http(
    recv: Node<'_>,
    args: &[Node<'_>],
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    // A receiver's struct may be declared in another file. Preserve the
    // net/http registration shape unless a local field type contradicts it.
    let receiver =
        if recv.kind() == "selector_expression" && !env.contains_key(&source[recv.byte_range()]) {
            RouterState::Prefix(String::new())
        } else {
            eval_receiver(recv, source, env)
        };
    let (Some(raw), Some(h)) = (
        args.first().and_then(|a| string_literal(*a, source)),
        args.get(1).and_then(|a| handler_name(*a, source)),
    ) else {
        return;
    };
    let Some((method, pat)) = parse_go_pattern(&raw) else {
        return;
    };
    let implicit_head = method == "GET";
    let mut recorded = false;
    for branch in receiver.branches() {
        if let Some(suffix) = branch.net_http_tainted_suffix() {
            let route = NativeRouteFact {
                method: method.clone(),
                path: join_if(suffix, &pat),
                handler: h.clone(),
                line,
                implicit_head,
            };
            sink.local_gaps.push(GoLocalGap {
                line,
                message: format!(
                    "Cannot resolve Go router prefix on line {line}. Keeping the unmounted route."
                ),
                routes: vec![route.clone()],
            });
            out.push(route);
            sink.owners.push((owner.clone(), None));
            recorded = true;
        } else if let Some(base) = branch.prefix().filter(|_| {
            matches!(
                branch.concrete(),
                RouterState::Prefix(_) | RouterState::Returned(_, ReturnedKind::Known(_))
            )
        }) {
            out.push(NativeRouteFact {
                method: method.clone(),
                path: join_if(base, &pat),
                handler: h.clone(),
                line,
                implicit_head,
            });
            sink.owners.push((owner.clone(), branch.slot()));
            recorded = true;
        }
    }
    if recorded {
        save_mounted_local(
            owner.as_deref(),
            NativeRouteFact {
                method,
                path: pat,
                handler: h,
                line,
                implicit_head,
            },
            sink,
        );
    }
}

#[expect(
    clippy::too_many_arguments,
    reason = "Propagates shared Go route walker state"
)]
pub(super) fn handle_verb(
    recv: Node<'_>,
    args: &[Node<'_>],
    method: &str,
    owner: Option<String>,
    source: &str,
    env: &HashMap<String, RouterState>,
    line: usize,
    sink: &mut WalkSink,
    out: &mut Vec<NativeRouteFact>,
) {
    let (state, Some(raw), Some(h)) = (
        eval_receiver(recv, source, env),
        args.first().and_then(|a| string_literal(*a, source)),
        args.get(1).and_then(|a| handler_name(*a, source)),
    ) else {
        return;
    };
    let mut save_raw = false;
    for branch in state.branches() {
        if let Some(suffix) = branch.tainted_suffix() {
            let routes = if raw.starts_with('/') || (!suffix.is_empty() && raw.is_empty()) {
                let route = NativeRouteFact {
                    method: method.to_string(),
                    path: join_if(suffix, &raw),
                    handler: h.clone(),
                    line,
                    implicit_head: false,
                };
                out.push(route.clone());
                sink.owners.push((owner.clone(), None));
                save_raw |= raw.starts_with('/');
                vec![route]
            } else {
                Vec::new()
            };
            sink.local_gaps.push(GoLocalGap {
                line,
                message: format!(
                    "Cannot resolve Go router prefix on line {line}. Keeping the unmounted route."
                ),
                routes,
            });
            continue;
        }
        let Some(base) = branch.prefix() else {
            continue;
        };
        let pending = raw.is_empty() && branch.pending_root();
        let known = matches!(branch.concrete(), RouterState::Prefix(p) if !p.is_empty());
        if raw.starts_with('/') || pending || (known && raw.is_empty()) {
            let route = NativeRouteFact {
                method: method.to_string(),
                path: join_if(base, &raw),
                handler: h.clone(),
                line,
                implicit_head: false,
            };
            if pending {
                sink.pending_roots.insert(route.clone());
            }
            out.push(route);
            sink.owners.push((owner.clone(), branch.slot()));
            save_raw |= raw.starts_with('/');
            if matches!(branch, RouterState::UnknownParameter) {
                sink.gaps.push(line);
            }
        }
    }
    if save_raw {
        save_mounted_local(
            owner.as_deref(),
            NativeRouteFact {
                method: method.to_string(),
                path: raw,
                handler: h,
                line,
                implicit_head: false,
            },
            sink,
        );
    }
}
