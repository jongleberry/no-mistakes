use super::{name, BTreeMap, BTreeSet, Expr, Site, Spanned};

pub(super) fn classify(
    base: &Expr,
    pool: Option<usize>,
    helpers: &BTreeMap<String, usize>,
    params: &BTreeMap<String, usize>,
    held: &BTreeSet<usize>,
) -> Option<Site> {
    let line = base.span().start().line;
    if pool.is_some_and(|p| held.contains(&p)) {
        return Some(Site {
            line,
            callee: "acquire".into(),
            external: None,
        });
    }
    let Expr::Call(call) = base else { return None };
    let Expr::Path(path) = &*call.func else {
        return None;
    };
    let parts: Vec<_> = path
        .path
        .segments
        .iter()
        .map(|s| s.ident.to_string())
        .collect();
    match parts.as_slice() {
        [module, method] => Some(Site {
            line,
            callee: format!("{module}::{method}"),
            external: Some(module.clone()),
        }),
        [helper] => {
            let pool = name(call.args.get(*helpers.get(helper)?)?)?;
            held.contains(params.get(&pool)?).then(|| Site {
                line,
                callee: helper.clone(),
                external: None,
            })
        }
        _ => None,
    }
}
