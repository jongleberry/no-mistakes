use anyhow::Result;
use no_mistakes_core::codebase::testing_analysis::ReverseQueryTestImpactInput;

pub(crate) fn run_reverse_query_test_impact(
    input: ReverseQueryTestImpactInput<'_>,
) -> Result<(
    Vec<String>,
    no_mistakes_core::codebase::ts_source::facts::TsFactMap,
)> {
    let prepared_impact =
        no_mistakes_core::tests::build_test_impact_graph_for_reverse_query_with_prepared(
            no_mistakes_core::tests::ReverseQueryImpactRequest {
                root: input.root,
                tsconfig_path: input.tsconfig_path,
                config: input.config,
                config_path: None,
                visible: input.visible,
                sources: input.sources,
                session: input.session,
                ordinary_graph_files: input.ordinary_graph_files,
            },
        )?;
    let (impact_graph, facts) = prepared_impact.into_parts();
    let plan = super::impact::generate_impact_plan_with_prepared(
        &no_mistakes_core::tests::ImpactArgs {
            entrypoints: vec![input.abs_file.display().to_string()],
            // Pass an empty structured symbol so a literal `#` in the path is not
            // parsed as a `file#symbol` entrypoint.
            entrypoint_symbols: vec![Some(String::new())],
            include_symbols: false,
            root: input.root.to_path_buf(),
            config: None,
            tsconfig: input.tsconfig_path.map(std::path::Path::to_path_buf),
            format: None,
            json: false,
        },
        input.root,
        input.config,
        impact_graph,
    )?;
    let tests = plan
        .selected_tests
        .into_iter()
        .map(|test| test.test_file)
        .collect();
    Ok((tests, facts))
}
