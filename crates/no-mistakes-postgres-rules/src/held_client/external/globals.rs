use super::{ArgExpr, CallSite, CallTarget, FileProjection};

pub(super) fn is_global_fetch(file: &FileProjection, site: &CallSite) -> bool {
    match &site.callee_expr {
        ArgExpr::Local { scope: 0, name } if name == "fetch" => {
            site.target == CallTarget::Unknown && is_unshadowed_global(file, "fetch")
        }
        ArgExpr::Member(inner, prop) if prop == "fetch" => {
            matches!(inner.as_ref(), ArgExpr::Local { scope: 0, name } if name == "globalThis")
                && is_unshadowed_global(file, "globalThis")
        }
        _ => false,
    }
}

fn is_unshadowed_global(file: &FileProjection, name: &str) -> bool {
    !file.imports.contains_key(name)
        && !file.module_callables.contains_key(name)
        && !file
            .local_aliases
            .iter()
            .any(|a| a.scope == 0 && a.name == name)
        && !file
            .binding_constructs
            .iter()
            .any(|b| b.scope == 0 && b.name == name)
}
