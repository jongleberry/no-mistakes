use super::{config, GraphBuildPlan, NoMistakesConfig, Options, Traversal, RULE_ID};

pub fn graph_plan(config: &NoMistakesConfig) -> Option<GraphBuildPlan> {
    let mut mock_boundaries = false;
    let mut call_module_lookup = false;
    let mut rust_calls = false;
    let mut csharp_calls = false;
    let mut swift_calls = false;
    let mut calls = false;
    for application in config.rule_applications(RULE_ID) {
        let Ok(options) = application.try_rule_options::<Options>() else {
            mock_boundaries = true;
            calls = true;
            continue;
        };
        if options.native() {
            rust_calls |= options.rust;
            csharp_calls |= options.csharp;
            swift_calls |= options.swift;
            continue;
        }
        calls = true;
        mock_boundaries |= matches!(options.traversal, Traversal::Transitive);
        call_module_lookup |= options
            .targets
            .iter()
            .any(|t| matches!(t, config::Target::ModuleExport(_)));
        call_module_lookup |= options
            .roots
            .iter()
            .any(|root| matches!(root, config::Root::Callback(_)));
    }
    config.rule_configured(RULE_ID).then(|| GraphBuildPlan {
        calls,
        rust_calls,
        csharp_calls,
        swift_calls,
        call_module_lookup,
        imports: mock_boundaries,
        assets: mock_boundaries,
        mock_boundaries,
        ..Default::default()
    })
}
