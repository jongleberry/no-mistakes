use super::{ApplicationCheck, NodeId, RuleFinding, Traversal, RULE_ID};
use no_mistakes_core::codebase::dependencies::graph::{CallRoot, ComponentLoads};
use no_mistakes_core::codebase::rules::path_filter::RulePathFilter;
use no_mistakes_core::codebase::ts_source::{is_component, relative_slash_path};

pub(super) fn select(
    input: &ApplicationCheck<'_>,
    roots: &mut Vec<NodeId>,
    filter: &RulePathFilter,
) -> (Vec<(u32, RuleFinding)>, ComponentLoads) {
    let graph = input.graph;
    if !graph.has_component_inputs() {
        return Default::default();
    }
    let configured = super::root_files(roots);
    let required = if matches!(input.options.traversal, Traversal::Transitive) {
        graph.import_sources_with_projection(roots, None, None)
    } else {
        configured.iter().cloned().collect()
    };
    let mut imported = no_mistakes_core::fx::fx_set();
    for (owner, scripts) in graph.component_scripts() {
        if required.contains(owner) && filter.is_match(owner) {
            if configured.binary_search(owner).is_ok() {
                roots.extend(graph.expand_call_roots(&[CallRoot::Files {
                    files: scripts.clone(),
                }]));
            } else {
                imported.insert(NodeId::file(owner));
            }
        }
    }
    roots.sort();
    roots.dedup();
    let gaps = graph
        .component_resource_gaps()
        .into_iter()
        .filter(|(path, _)| is_component(path) && required.contains(*path) && filter.is_match(path))
        .map(|(path, reason)| {
            (
                0,
                RuleFinding {
                    rule: RULE_ID.into(),
                    file: relative_slash_path(input.root, path),
                    line: 1,
                    target: Some("unknown component script".into()),
                    message: input
                        .application
                        .with_message(format!("cannot check calls in component script: {reason}")),
                    import: None,
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                },
            )
        })
        .collect();
    (
        gaps,
        graph.component_loads(&required, imported, input.facts),
    )
}
