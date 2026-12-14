use super::provenance::{collect_item_fns, eval_block, FileEnv, PathKind};
use std::collections::HashMap;

pub(super) fn collect_fn_returns(
    file: &syn::File,
    fixture_dirs: &[&str],
) -> HashMap<String, PathKind> {
    let mut fns = Vec::new();
    collect_item_fns(&file.items, &mut fns);
    let mut returns = HashMap::new();
    for _ in 0..4 {
        let mut changed = false;
        let env = FileEnv {
            fixture_dirs,
            fn_returns: returns.clone(),
        };
        for item in &fns {
            let name = item.sig.ident.to_string();
            let mut locals = HashMap::new();
            let kind = eval_block(&item.block, &env, &mut locals);
            if matches!(kind, PathKind::LiveRoot(_) | PathKind::Fixture)
                && returns.get(&name).copied() != Some(kind)
            {
                returns.insert(name, kind);
                changed = true;
            }
        }
        if !changed {
            break;
        }
    }
    returns
}
