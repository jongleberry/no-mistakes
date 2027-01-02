pub fn run(mut args: TraverseArgs, direction: Direction) -> Result<()> {
    args.canonicalize_dependents(direction);
    let _diagnostics = crate::diagnostics::LegacyDiagnosticsGuard::new(args.timings, false);
    let cwd_early = std::env::current_dir().context("reading current directory")?;
    let mut timings = crate::codebase::timing::PhaseTimings::start();

    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let (result, shared) = collect_with_context(&args, direction, &cwd_early, &mut timings)?;
    #[expect(
        clippy::mem_forget,
        reason = "the CLI exits after the output; freeing millions of facts one by one only delays it"
    )]
    std::mem::forget(shared);
    let mut computed = std::collections::BTreeMap::<_, Vec<String>>::new();
    for diagnostic in &result.diagnostics {
        let kind = diagnostic.kind;
        if matches!(
            kind,
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::DotnetMsbuildFallback
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::IncompleteCheckout
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::BuildOutputImportsSkipped
        ) {
            crate::diagnostics::print_stderr(format_args!("warning: {}", diagnostic.detail));
        }
        if let (
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::EmptyQueueGlob
            | crate::codebase::ts_resolver::TsConfigDiagnosticKind::AngularConfigUnreadable,
            Some(config),
        ) = (kind, &diagnostic.config)
        {
            crate::diagnostics::print_stderr(format_args!(
                "warning: {}: {}",
                config.display(),
                diagnostic.detail
            ));
        }
        if kind == crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnknownTypesVersion
            && matches!(format, Format::Human | Format::Md | Format::Paths)
        {
            if let Some(file) = &diagnostic.file {
                crate::diagnostics::print_stderr(format_args!(
                    "warning: {}: {}",
                    file.strip_prefix(&result.root).unwrap_or(file).display(),
                    diagnostic.detail
                ));
            }
        }
        if kind == crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableMarkdown {
            if let Some(file) = &diagnostic.file {
                crate::diagnostics::print_stderr(format_args!(
                    "warning: {}: {}",
                    file.display(),
                    diagnostic.detail
                ));
            }
        }
        if matches!(
            kind,
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::DeletedEntrypoint
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::MissingTraversalRoot
        )
        {
            if let Some(file) = &diagnostic.file {
                crate::diagnostics::print_stderr(format_args!(
                    "warning: {}: {}",
                    file.display(),
                    diagnostic.detail
                ));
            }
        }
        if matches!(
            kind,
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::SwiftManifestIncomplete
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::SwiftXcodeIncomplete
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::OmittedServerRoute
                | crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnprovenPythonReceiver
        ) {
            if let Some(file) = &diagnostic.file {
                let line = diagnostic
                    .line
                    .map(|line| format!(":{line}"))
                    .unwrap_or_default();
                crate::diagnostics::print_stderr(format_args!(
                    "warning: {}{}: {}",
                    file.display(),
                    line,
                    diagnostic.detail
                ));
            }
            continue;
        }
        let suffix = match kind {
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::ComputedImport
            | crate::codebase::ts_resolver::TsConfigDiagnosticKind::JsdocImport => {
                if let Some(file) = &diagnostic.file {
                    computed
                        .entry(&diagnostic.detail)
                        .or_default()
                        .push(file.display().to_string());
                }
                continue;
            }
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableLaunchFolder
            | crate::codebase::ts_resolver::TsConfigDiagnosticKind::SourceParseError
            | crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnconfiguredLanguage
            | crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnplacedRustName => "",
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnanalyzableGoSource => {
                " Go interface dependencies may be incomplete."
            }
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadRustInclude => {
                " Rust dependencies may be incomplete."
            }
            crate::codebase::ts_resolver::TsConfigDiagnosticKind::UnreadableSource => {
                " Its dependencies are missing from this result."
            }
            _ => continue,
        };
        if let Some(file) = &diagnostic.file {
            crate::diagnostics::print_stderr(format_args!(
                "warning: {}: {}.{suffix}",
                file.display(),
                diagnostic.detail
            ));
        }
    }
    for (detail, files) in computed {
        if let [file] = files.as_slice() {
            crate::diagnostics::print_stderr(format_args!("warning: {file}: {detail}."));
        } else {
            crate::diagnostics::print_stderr(format_args!(
                "warning: {detail}.\n  {}",
                files.join("\n  ")
            ));
        }
    }
    let output_result = output_results(&args, &result, format);

    timings.mark("output");
    if args.timings {
        timings.print_stderr();
    }

    output_result?;
    Ok(())
}

pub fn run_json(mut args: TraverseArgs, direction: Direction) -> Result<String> {
    args.canonicalize_dependents(direction);
    let cwd_early = std::env::current_dir().context("reading current directory")?;
    let mut timings = crate::codebase::timing::PhaseTimings::start();
    let result = collect_and_filter_entries(&args, direction, &cwd_early, &mut timings)?;
    result_json(&args, &result)
}

pub fn result_json(args: &TraverseArgs, result: &TraversalResult) -> Result<String> {
    String::from_utf8(result_json_bytes(args, result)?)
        .context("dependency JSON output must be UTF-8")
}

pub fn result_json_bytes(args: &TraverseArgs, result: &TraversalResult) -> Result<Vec<u8>> {
    let root_strings = output_root_strings(args);
    let mut out = Vec::new();
    write_output_results(Format::Json, &root_strings, result, &mut out)?;
    Ok(out)
}

fn output_results(args: &TraverseArgs, result: &TraversalResult, format: Format) -> Result<()> {
    let root_strings = output_root_strings(args);
    let stdout = io::stdout();
    let mut out = stdout.lock();
    write_output_results(format, &root_strings, result, &mut out)
}

fn output_root_strings(args: &TraverseArgs) -> Vec<String> {
    args.files
        .iter()
        .enumerate()
        .map(|(index, file)| {
            let file = file.display().to_string();
            match args.file_symbols.get(index).and_then(Option::as_deref) {
                Some(symbol) => format!("{file}#{symbol}"),
                None => file,
            }
        })
        .collect()
}
