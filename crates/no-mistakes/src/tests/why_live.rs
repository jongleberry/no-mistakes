fn run_live_analysis(
    args: &WhyArgs,
    root: &Path,
    test_rel: &str,
) -> Result<BTreeMap<String, Vec<WhyStep>>> {
    // Generate plan live to find all connections and warn/fallback correctly
    let plan_args = PlanArgs {
        framework: args
            .framework
            .as_ref()
            .map(|_| crate::tests::TestFramework::Cargo),
        root: root.to_path_buf(),
        config: args.config.clone(),
        tsconfig: args.tsconfig.clone(),
        base: None,
        head: None,
        from_git_diff: None,
        changed_file: args.changed.clone().into_iter().collect(),
        changed_files: None,
        changes: None,
        diff: None,
        diff_stdin: false,
        diff_command: None,
        entrypoints: Vec::new(),
        entrypoint_symbols: Vec::new(),
        include_symbols: false,
        diff_content: None,
        environment: "pre-push".to_string(),
        limit_percent: None,
        limit_files: None,
        global_config_fallback: None,
        unresolved_config: None,
        direct_test_owner: false,
        format: None,
        json: true,
        include_comment: false,
        include_glob: Vec::new(),
    };

    let plan = generate_plan(&plan_args)?;
    if args.framework.is_some() && (!plan.warnings.is_empty() || !plan.incomplete.is_empty()) {
        anyhow::bail!(
            "Cargo explanation has planner diagnostics: {}",
            serde_json::to_string(&(&plan.warnings, &plan.incomplete))?
        );
    }
    let dotnet_diagnostics: Vec<_> = plan
        .warnings
        .iter()
        .filter(|warning| {
            matches!(
                warning.r#type.as_str(),
                "dotnet-msbuild-fallback" | "dotnet-incomplete-project"
            )
        })
        .collect();
    if !dotnet_diagnostics.is_empty() {
        anyhow::bail!(
            ".NET explanation has planner diagnostics: {}",
            serde_json::to_string(&dotnet_diagnostics)?
        );
    }
    Ok(steps_from_plan(&plan, test_rel, None))
}

fn relative_path_str(root: &Path, path: &Path) -> String {
    let absolute = crate::config::resolve(root, path);
    let absolute_normalized = no_mistakes::codebase::ts_resolver::normalize_path(&absolute);
    no_mistakes::codebase::ts_source::relative_slash_path(root, &absolute_normalized)
}
