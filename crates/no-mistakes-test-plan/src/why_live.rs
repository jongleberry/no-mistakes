fn run_live_analysis(
    args: &WhyArgs,
    root: &Path,
) -> Result<(TestPlan, PreparedTestPlanRequest)> {
    // Generate plan live to find all connections and warn/fallback correctly
    let plan_args = PlanArgs {
        framework: args
            .framework
            .as_ref()
            .map(|_| no_mistakes_core::tests::TestFramework::Cargo),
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
        full_warning_files: false,
        include_comment: false,
        include_glob: Vec::new(),
        configuration: None,
    };

    // `generate_plan`, keeping the session so the .NET check can borrow its facts.
    let (plan, prepared) = no_mistakes_core::ast::with_request_parse_cache(|| -> Result<_> {
        let prepared = PreparedTestPlanRequest::prepare(&plan_args)?;
        let plan = generate_plan_with_prepared(prepared.args(), &prepared, None)?;
        Ok((plan, prepared))
    })?;
    // The steps have no field for the plan's warnings.
    let sources = prepared.source_store();
    sources.print_python_import_gaps(&prepared.root);
    // An unknown changed file says nothing against the paths of the other files.
    // An unread page only adds tests, and the path that it adds starts at the page.
    let warnings: Vec<_> = plan
        .warnings
        .iter()
        .filter(|warning| {
            !warning.is_unknown_changed_file()
                && warning.r#type != "unreadable-source"
                && warning.r#type != no_mistakes_core::tests::unread_markdown::WARNING_TYPE
        })
        .collect();
    if args.framework.is_some() && (!warnings.is_empty() || !plan.incomplete.is_empty()) {
        anyhow::bail!(
            "Cargo explanation has planner diagnostics: {}",
            serde_json::to_string(&(&warnings, &plan.incomplete))?
        );
    }
    Ok((plan, prepared))
}

/// An unread file cannot take back a path that was found, but it could hold
/// the missing one. A saved plan names the files in its own `warnings`.
fn with_unread_sources(
    args: &WhyArgs,
    plan: &TestPlan,
    mut steps: WhyStepsByChangedFile,
) -> Result<WhyStepsByChangedFile> {
    let unread = plan
        .warnings
        .iter()
        .filter(|warning| args.framework.is_some() && warning.r#type == "unreadable-source")
        .map(|warning| format!("{}: {}", warning.file, warning.message))
        .collect::<Vec<_>>()
        .join("; ");
    if unread.is_empty() {
        return Ok(steps);
    }
    anyhow::ensure!(!steps.is_empty(), "cannot explain the test: {unread}");
    add_failure(&mut steps, &unread);
    Ok(steps)
}

/// Name a failure on the first step of every path, after any Cargo reason.
fn add_failure(steps: &mut WhyStepsByChangedFile, failure: &str) {
    for first in steps.values_mut().filter_map(|path| path.first_mut()) {
        first.fallback_reason = Some(match first.fallback_reason.take() {
            Some(reason) => format!("{reason}; {failure}"),
            None => failure.to_owned(),
        });
    }
}

/// A .NET project that failed to load cannot take back a path that was found,
/// so found paths carry the failure. It could hold the missing path, so an
/// empty result fails instead. Neither applies to a test no .NET project could
/// own. File `.` is the SDK-absent note, not a project.
fn with_dotnet_failures(
    args: &WhyArgs,
    context: &WhyContext,
    plan: &TestPlan,
    prepared: Option<&PreparedTestPlanRequest>,
    mut steps: WhyStepsByChangedFile,
) -> Result<WhyStepsByChangedFile> {
    let failed: Vec<_> = plan
        .warnings
        .iter()
        .filter(|warning| warning.r#type == "dotnet-msbuild-fallback" && warning.file != ".")
        .collect();
    let files: Vec<&str> = failed.iter().map(|warning| warning.file.as_str()).collect();
    // A live plan's facts are keyed under its own, canonical root.
    if !no_mistakes_core::codebase::test_discovery::could_own_with_facts(
        prepared.map_or(&context.root, |prepared| &prepared.root),
        args.config.as_deref(),
        &context.test_rel,
        &files,
        prepared.and_then(PreparedTestPlanRequest::dotnet_facts),
    )? {
        return Ok(steps);
    }
    let failures = failed
        .iter()
        .map(|warning| format!("{}: {}", warning.file, warning.message))
        .collect::<Vec<_>>()
        .join("; ");
    anyhow::ensure!(
        !steps.is_empty(),
        "cannot explain the test because configured .NET project(s) failed to load: {failures}"
    );
    add_failure(
        &mut steps,
        &format!(".NET project(s) failed to load: {failures}"),
    );
    Ok(steps)
}

fn relative_path_str(root: &Path, path: &Path) -> String {
    let absolute = no_mistakes_core::config::resolve(root, path);
    let absolute_normalized = no_mistakes_core::codebase::ts_resolver::normalize_path(&absolute);
    no_mistakes_core::codebase::ts_source::relative_slash_path(root, &absolute_normalized)
}
