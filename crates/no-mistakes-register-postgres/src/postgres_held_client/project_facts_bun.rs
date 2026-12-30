use no_mistakes_core::codebase::dependencies::extract::{ValueExpression, ValueFlowFacts};
use no_mistakes_core::fx::FxHashMap;
use no_mistakes_postgres_rules::held_client::model::{ConstructSite, ImportBinding};

pub(super) fn bun_redis_construct_at(
    start: u32,
    flow: &ValueFlowFacts,
    imports: &FxHashMap<String, ImportBinding>,
    module_callables: &FxHashMap<String, u32>,
) -> Option<ConstructSite> {
    let call = flow.calls.iter().find(|c| c.offset == start)?;
    let ValueExpression::Member(inner, prop) = &call.callee else {
        return None;
    };
    if prop != "RedisClient" {
        return None;
    }
    let is_unshadowed = |name: &str| {
        !imports.contains_key(name)
            && !module_callables.contains_key(name)
            && !flow.bindings.iter().any(|b| b.scope == 0 && b.name == name)
            && !flow
                .held_client
                .binding_constructs
                .contains_key(&(0, name.to_owned()))
    };
    let is_bun = match inner.as_ref() {
        ValueExpression::Named { name, scope, .. } if name == "Bun" && scope.is_none() => {
            is_unshadowed("Bun")
        }
        ValueExpression::Member(root, bun_prop) if bun_prop == "Bun" => matches!(
            root.as_ref(),
            ValueExpression::Named { name, scope, .. }
                if name == "globalThis" && scope.is_none() && is_unshadowed("globalThis")
        ),
        _ => false,
    };
    is_bun.then(|| ConstructSite {
        offset: start,
        specifier: "bun".to_owned(),
        export_path: "RedisClient".to_owned(),
        target_file: None,
    })
}
