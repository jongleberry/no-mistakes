fn validate_diff_sources(sources: [bool; 4]) -> AnyhowResult<()> {
    anyhow::ensure!(
        sources.into_iter().filter(|present| *present).count() <= 1,
        "diff, diffFile, diffStdin, and diffCommand are mutually exclusive"
    );
    Ok(())
}

pub(crate) fn build_impacted_checks_args(
    options: ImpactedChecksOptions,
) -> AnyhowResult<no_mistakes::impacted_checks::ImpactedChecksArgs> {
    validate_head_requires_base(options.base.as_deref(), options.head.as_deref())?;
    validate_diff_sources([
        options.diff.is_some(),
        options.diff_file.is_some(),
        options.diff_stdin,
        options.diff_command.is_some(),
    ])?;
    Ok(no_mistakes::impacted_checks::ImpactedChecksArgs {
        files: Vec::new(),
        root: options
            .root
            .map(PathBuf::from)
            .unwrap_or_else(|| ".".into()),
        config: options.config.map(PathBuf::from),
        tsconfig: options.tsconfig.map(PathBuf::from),
        base: options.base,
        head: options.head,
        changed_file: strings_to_paths(options.changed_files),
        changed_files: options.changed_files_file.map(PathBuf::from),
        diff: options.diff_file.map(PathBuf::from),
        diff_stdin: options.diff_stdin,
        diff_command: options.diff_command,
        diff_content: options.diff,
        format: None,
        json: false,
        environment: options
            .environment
            .unwrap_or_else(|| "pre-push".to_string()),
        generic_only: options.generic_only,
        skip_always: options.skip_always,
        // N-API timings are collected into the structured response by the
        // binding; they must never print CLI progress to the Node process.
        timings: false,
        full_warning_files: options.full_warning_files,
        diagnose_empty: false,
        configuration: options.configuration,
    })
}
