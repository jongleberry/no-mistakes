use super::{Scope, SqlViewKeyDependencies};

pub(super) fn depends_on(
    scope: &Scope,
    index: usize,
    qualifier: &str,
    column: &str,
    conditions: &mut SqlViewKeyDependencies,
) -> bool {
    if scope.bindings.get(qualifier) == Some(&Some(index)) {
        return true;
    }
    if scope.join_outputs.get(qualifier).is_some_and(|output| {
        output
            .column_dependencies(Some(column))
            .filter(|dep| dep.index == index)
            .any(|dep| {
                if dep.conditions.is_empty() {
                    return true;
                }
                conditions.push(dep.conditions);
                false
            })
    }) {
        return true;
    }
    if let Some(sources) = scope
        .using_aliases
        .get(qualifier)
        .and_then(|columns| columns.get(column))
    {
        for source in sources.iter().filter(|source| source.index == index) {
            let Some(present) = source.column_presence(column) else {
                return true;
            };
            conditions.push(vec![present]);
        }
    }
    let Some(output) = scope.lateral_outputs.get(qualifier) else {
        return false;
    };
    if let Some(dependencies) = output.independence(column, index) {
        conditions.extend(dependencies);
        false
    } else {
        true
    }
}
