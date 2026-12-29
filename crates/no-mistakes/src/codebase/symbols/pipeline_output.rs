pub fn canonicalize_list_roots(args: &mut SymbolsArgs) {
    if args.mode == SymbolsMode::List {
        args.files
            .sort_unstable_by(|a, b| a.as_os_str().cmp(b.as_os_str()));
        args.files.dedup_by(|a, b| a.as_os_str() == b.as_os_str());
    }
}

pub fn run(mut args: SymbolsArgs) -> Result<()> {
    canonicalize_list_roots(&mut args);
    if crate::codebase::queries::lang_refs::requests_language_file(&args.files) {
        return crate::codebase::queries::lang_refs::run_symbols(args);
    }
    let _diagnostics = crate::diagnostics::LegacyDiagnosticsGuard::new(args.timings, false);
    let mut timings = crate::codebase::timing::PhaseTimings::start();
    if args.mode == SymbolsMode::SignatureImpact {
        let report = impact::collect_report(&args)?;
        timings.mark("parse+analysis");
        let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
        let stdout = io::stdout();
        let mut out = stdout.lock();
        impact::write_report(&report, format, &mut out)?;
        timings.mark("output");
        if args.timings {
            timings.print_stderr();
        }
        return Ok(());
    }
    let batch = collect_entries_with_timings(&args, Some(&mut timings))?;
    let format = resolve_format(args.json, args.format, io::stdout().is_terminal());
    let stdout = io::stdout();
    let mut out = stdout.lock();
    let entries = &batch.entries;
    let root_strs = &batch.roots;
    match format {
        Format::Json => output::write_batch(&batch, false, &mut out)?,
        Format::Md => output::write_md(root_strs, entries, &mut out)?,
        Format::Yml => output::write_batch(&batch, true, &mut out)?,
        Format::Paths => output::write_paths(entries, &mut out)?,
        Format::Human => output::write_human(root_strs, entries, &mut out)?,
    }
    timings.mark("output");
    if args.timings {
        timings.print_stderr();
    }
    for failure in &batch.unanalyzed {
        crate::diagnostics::print_stderr(format_args!(
            "warning: {}: {}",
            failure.file, failure.reason
        ));
    }
    anyhow::ensure!(
        batch.unanalyzed.is_empty(),
        "could not list symbols for every requested file"
    );
    Ok(())
}

pub fn run_json(mut args: SymbolsArgs) -> Result<String> {
    canonicalize_list_roots(&mut args);
    if crate::codebase::queries::lang_refs::requests_language_file(&args.files) {
        return crate::codebase::queries::lang_refs::symbols_json(&args)?
            .context("language symbols JSON");
    }
    if args.mode == SymbolsMode::SignatureImpact {
        return impact::report_json(args);
    }
    collect_entries(&args)?.json()
}

fn resolve_format(json: bool, format: Option<Format>, stdout_is_terminal: bool) -> Format {
    if json {
        Format::Json
    } else if let Some(format) = format {
        format
    } else if stdout_is_terminal {
        Format::Human
    } else {
        Format::Json
    }
}
