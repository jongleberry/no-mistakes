use super::functions::Function;
use super::helpers;
use super::{
    classify, name, owned, pools, statement, Acquisition, BTreeMap, Expr, Origins, Site, SiteKind,
    Spanned, Stmt,
};

pub(super) fn scan(
    function: Function<'_>,
    origins: &Origins,
    helpers: &BTreeMap<String, helpers::LocalHelper>,
    sites: &mut Vec<Site>,
) {
    let sig = function.sig();
    let mut origins = origins.scoped(sig, function.owner());
    let mut params = pools(sig, &origins.pools);
    let mut aliases = helpers.clone();
    let mut handles = BTreeMap::new();
    let mut held = BTreeMap::new();
    for (id, stmt) in function.block().stmts.iter().enumerate() {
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
        let mut pool = None;
        match origins.acquisition(e) {
            Some(Acquisition::Binding(receiver)) => {
                if origins.unknown_values.contains(&receiver) {
                    sites.push(Site {
                        line: e.span().start().line,
                        callee: receiver,
                        kind: SiteKind::UnresolvedPool,
                    });
                } else {
                    pool = params.get(&receiver).copied();
                }
            }
            Some(Acquisition::Unknown(receiver)) => {
                sites.push(Site {
                    line: e.span().start().line,
                    callee: receiver,
                    kind: SiteKind::UnresolvedPool,
                });
            }
            Some(Acquisition::Other) | None => {}
        }
        if !held.is_empty() {
            if let Some(base) = super::awaited(e) {
                if let Some(site) = classify::classify(
                    base,
                    pool,
                    function.owner(),
                    sig.inputs.len(),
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
            origins.rebind(&b, stmt, e, sig.inputs.len() + id, &mut params);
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
