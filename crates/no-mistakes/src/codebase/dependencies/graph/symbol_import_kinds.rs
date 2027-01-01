/// The relationship that carries a whole-module import, when it is followed.
fn followed_import(kind: EdgeKind, allowed: Option<&HashSet<EdgeKind>>) -> Option<EdgeKind> {
    let runtime = !matches!(
        kind,
        EdgeKind::TypeImport | EdgeKind::WorkspaceTypeImport | EdgeKind::Require
    );
    match allowed {
        Some(kinds) if !kinds.contains(&kind) => {
            (runtime && kinds.contains(&EdgeKind::RouteImport)).then_some(EdgeKind::RouteImport)
        }
        _ => Some(kind),
    }
}

fn is_module_import(kind: EdgeKind) -> bool {
    matches!(
        kind,
        EdgeKind::Import
            | EdgeKind::TypeImport
            | EdgeKind::DynamicImport
            | EdgeKind::ConditionalDynamicImport
            | EdgeKind::Require
            | EdgeKind::ConditionalRequire
            | EdgeKind::RouteImport
            | EdgeKind::WorkspaceImport
            | EdgeKind::WorkspaceTypeImport
    )
}
