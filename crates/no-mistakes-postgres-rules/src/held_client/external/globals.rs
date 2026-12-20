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

pub(super) fn is_global_bun(file: &FileProjection, expr: &ArgExpr) -> bool {
    match expr {
        ArgExpr::Local { scope: 0, name } if name == "Bun" => is_unshadowed_global(file, "Bun"),
        ArgExpr::Member(inner, prop) if prop == "Bun" => {
            matches!(inner.as_ref(), ArgExpr::Local { scope: 0, name } if name == "globalThis")
                && is_unshadowed_global(file, "globalThis")
        }
        _ => false,
    }
}

pub(super) fn is_global_bun_redis(file: &FileProjection, expr: &ArgExpr) -> bool {
    matches!(expr, ArgExpr::Member(inner, prop) if prop == "redis" && is_global_bun(file, inner))
}

pub(super) fn is_bun_redis_export_path(export_path: &str) -> bool {
    let path = export_path.strip_prefix("default.").unwrap_or(export_path);
    matches!(path, "redis" | "RedisClient")
        || path.starts_with("redis.")
        || path.starts_with("RedisClient.")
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
