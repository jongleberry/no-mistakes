use super::{DepGraph, Path, ValueExpression};

pub(super) fn calls_factory_result(
    imports: &crate::fx::FxHashSet<&str>,
    namespaces: &crate::fx::FxHashMap<&str, &Path>,
    graph: &DepGraph,
    path: &Path,
    callee: &ValueExpression,
    (producer, local): (&Path, &str),
) -> bool {
    match callee {
        ValueExpression::Named {
            name,
            scope: Some(0),
            ..
        } => path == producer && name == local,
        // Imports have no local lexical frame. Shadows have their own scope.
        ValueExpression::Named {
            name, scope: None, ..
        } => imports.contains(name.as_str()),
        ValueExpression::Member(receiver, member) => {
            let ValueExpression::Named {
                name, scope: None, ..
            } = receiver.as_ref()
            else {
                return false;
            };
            namespaces
                .get(name.as_str())
                .and_then(|module| graph.resolve_exported_value_binding(module, member))
                == Some((producer, local))
        }
        _ => false,
    }
}
