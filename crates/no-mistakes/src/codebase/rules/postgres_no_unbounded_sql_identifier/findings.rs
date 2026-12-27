use super::diagnostic_message;
use super::{Path, DepGraph, CheckFactMap, RegistryRoutes, SqlCall, Provenance, RuleFinding, shadowed_process, unique_namespace_member, imported_unbounded, local_env_alias, parameter, query_result_binding, unique_export, finding, RULE_ID};

pub(super) fn identifier_finding(
    root: &Path,
    graph: &DepGraph,
    facts: &CheckFactMap,
    routes: &RegistryRoutes<'_>,
    call: &SqlCall<'_>,
    provenance: &Provenance,
) -> Option<RuleFinding> {
    match provenance {
        Provenance::UnresolvedHelper => None,
        Provenance::ProcessEnv(key) => {
            if shadowed_process(facts, &call.file) {
                return None;
            }
            Some(message(
                root,
                call,
                &format!("process.env.{key}"),
                Some(format!("process.env.{key}")),
            ))
        }
        Provenance::Reference { name, scope, .. } => {
            named_finding(root, graph, facts, routes, call, (*scope, name))
        }
        Provenance::Namespace {
            local, exported, ..
        } => {
            let unique = unique_namespace_member(graph, facts, &call.file, local, exported)?;
            imported_unbounded(root, facts, call, unique.producer, &unique.exported, local)
        }
    }
}

fn named_finding(
    root: &Path,
    graph: &DepGraph,
    facts: &CheckFactMap,
    routes: &RegistryRoutes<'_>,
    call: &SqlCall<'_>,
    (scope, name): (usize, &str),
) -> Option<RuleFinding> {
    if local_env_alias(facts, &call.file, name) || parameter(facts, &call.file, scope, name) {
        return Some(message(root, call, name, Some(name.to_string())));
    }
    if query_result_binding(facts, &call.file, name) {
        return Some(message(root, call, name, Some(name.to_string())));
    }
    let unique = unique_export(graph, facts, routes, &call.file, name)?;
    if unique.producer == call.file {
        return None;
    }
    imported_unbounded(root, facts, call, unique.producer, &unique.exported, name)
}

pub(super) fn message(
    root: &Path,
    call: &SqlCall<'_>,
    producer: &str,
    import: Option<String>,
) -> RuleFinding {
    finding(
        root,
        RULE_ID,
        &call.file,
        call.call.line,
        diagnostic_message(producer),
        import,
        Some(producer.to_string()),
    )
}
