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
    with_dotnet_failures(&plan, steps_from_plan(&plan, test_rel, None))
}

/// A .NET project that failed to load cannot take back a path that was found,
/// so found paths carry the failure. It could hold the missing path, so an
/// empty result fails instead. File `.` is the SDK-absent note, not a project.
fn with_dotnet_failures(
    plan: &TestPlan,
    mut steps: WhyStepsByChangedFile,
) -> Result<WhyStepsByChangedFile> {
    let failures = plan
        .warnings
        .iter()
        .filter(|warning| warning.r#type == "dotnet-msbuild-fallback" && warning.file != ".")
        .map(|warning| format!("{}: {}", warning.file, warning.message))
        .collect::<Vec<_>>()
        .join("; ");
    if failures.is_empty() {
        return Ok(steps);
    }
    anyhow::ensure!(
        !steps.is_empty(),
        "cannot explain the test because configured .NET project(s) failed to load: {failures}"
    );
    for first in steps.values_mut().filter_map(|path| path.first_mut()) {
        first.fallback_reason = Some(format!(".NET project(s) failed to load: {failures}"));
    }
    Ok(steps)
}

fn relative_path_str(root: &Path, path: &Path) -> String {
    let absolute = crate::config::resolve(root, path);
    let absolute_normalized = no_mistakes::codebase::ts_resolver::normalize_path(&absolute);
    no_mistakes::codebase::ts_source::relative_slash_path(root, &absolute_normalized)
}
