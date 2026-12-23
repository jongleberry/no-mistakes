//! Walk one function body and report what runs while a connection is held.

use super::classify::{self, classify, LocalHelper};
use super::imports::pools;
use super::origins::Origin;
use super::origins::Origins;
use super::receiver::{acquired_receiver, Receiver};
use super::{awaited, name, owned, statement, Site, SiteKind};
use std::collections::BTreeMap;
use syn::{spanned::Spanned, Block, Expr, Signature, Stmt};

pub(super) fn analyze(
    sig: &Signature,
    block: &Block,
    mut origins: Origins,
    helpers: &BTreeMap<String, LocalHelper>,
    sites: &mut Vec<Site>,
) {
    let mut params = pools(sig, &origins.pools);
    let mut aliases = helpers.clone();
    let mut handles = BTreeMap::new();
    let mut held = BTreeMap::new();
    // Pool fields take identities after the parameters. Like parameters, two
    // different fields are assumed to be different pools.
    let independent = sig.inputs.len() + block.stmts.len();
    let mut next_field = sig.inputs.len();
    for (id, stmt) in block.stmts.iter().enumerate() {
        let Some((binding, e)) = statement(stmt) else {
            continue;
        };
        let returning = matches!(e, Expr::Return(_));
        let e = match e {
            Expr::Return(ret) => {
                let Some(value) = ret.expr.as_deref() else {
                    break;
                };
                value
            }
            _ => e,
        };
        if let Some(key) = classify::dropped_owner(e).and_then(|n| handles.remove(&n)) {
            held.remove(&key);
        }
        // The pool field this statement acquires from, or binds with `let`.
        let mut field = None;
        let receiver = match acquired_receiver(e, &origins) {
            Receiver::None => {
                if let Some((path, Origin::Pool)) = origins.field_access(e) {
                    field = Some(path);
                }
                None
            }
            Receiver::Binding(binding) => Some(binding),
            Receiver::Field(path) => {
                field = Some(path.clone());
                Some(path)
            }
            Receiver::Unresolved(callee) => {
                sites.push(Site {
                    line: e.span().start().line,
                    callee,
                    kind: SiteKind::UnresolvedPool,
                });
                None
            }
        };
        if let Some(path) = field {
            params.entry(path).or_insert_with(|| {
                next_field += 1;
                next_field - 1
            });
        }
        let pool = receiver.and_then(|p| params.get(&p).copied());
        if !held.is_empty() {
            if let Some(base) = awaited(e) {
                if let Some(site) = classify(
                    base,
                    pool,
                    independent,
                    &aliases,
                    &params,
                    &held.values().copied().collect(),
                ) {
                    sites.push(site);
                }
            }
        }
        if returning {
            break;
        }
        if let Some(b) = binding {
            let source = name(e);
            let moved = owned(e).and_then(|n| handles.remove(&n));
            let helper = source.as_ref().and_then(|n| aliases.get(n)).copied();
            origins.rebind(&b, stmt, e, independent + id, &mut params);
            aliases.remove(&b);
            // Assignment drops the old value after evaluating the RHS. Shadowing keeps it alive.
            if let Some(old) = handles.remove(&b) {
                if matches!(stmt, Stmt::Expr(Expr::Assign(_), _)) {
                    if classify::takes_owner(e, &b) {
                        sites.push(Site {
                            line: e.span().start().line,
                            callee: b.clone(),
                            kind: SiteKind::UnresolvedOwner,
                        });
                        // The helper may return the same owner. A later drop still releases it.
                        handles.insert(b, old);
                        continue;
                    }
                    held.remove(&old);
                }
            }
            if let Some(pool) = pool {
                held.insert(id, pool);
                handles.insert(b, id);
            } else if let Some(key) = moved {
                handles.insert(b, key);
            } else if let Some(index) = helper {
                aliases.insert(b, index);
            }
        }
    }
}
