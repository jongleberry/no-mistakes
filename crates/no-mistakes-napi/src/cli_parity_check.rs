pub(crate) fn check_json_impl(options: serde_json::Value) -> napi::Result<String> {
    run_check(options, false)
}

pub(crate) fn write_check_baseline_json_impl(options: serde_json::Value) -> napi::Result<String> {
    run_check(options, true)
}

fn run_check(options: serde_json::Value, write_baseline: bool) -> napi::Result<String> {
    let function = match write_baseline {
        true => crate::option_fields::SharedOptionsFunction::WriteCheckBaseline,
        false => crate::option_fields::SharedOptionsFunction::Check,
    };
    crate::option_fields::reject_unread(function, &options)?;
    let has_files = options.get("files").is_some();
    let options = parse_options_value::<ProjectOptions>(options)?;
    if !write_baseline && options.allow_growth {
        return Err(napi::Error::from_reason(
            "allowGrowth requires writeCheckBaseline",
        ));
    }
    let observer = options.timings.then(|| {
        no_mistakes::diagnostics::current()
            .unwrap_or_else(|| no_mistakes::diagnostics::InvocationObserver::new(false))
    });
    let _guard = observer.as_ref().map(|observer| {
        no_mistakes::diagnostics::InvocationGuard::install(std::sync::Arc::clone(observer))
    });
    let root = resolve_project_root(options.root.as_deref()).map_err(to_napi_error)?;
    let run = match (write_baseline, options.allow_growth) {
        (false, _) => no_mistakes::check_runner::run_all_with_options,
        (true, false) => no_mistakes::check_runner::write_baseline,
        (true, true) => no_mistakes::check_runner::write_baseline_allow_growth,
    };
    let results = run(
        root,
        options.config.map(PathBuf::from),
        options.tsconfig.map(PathBuf::from),
        options.include_suppressed,
        options.include_runner_config_deadlines,
        no_mistakes::check_runner::AnalysisOptions {
            transfer: options.transfer,
            effort: options.effort,
            include_sql_verdicts: options.include_sql_verdicts,
            files: has_files.then_some(options.files),
            only: options.only,
            skip: options.skip,
            connection_env: options.connection_env,
            catalog_conflicts: options.catalog_conflicts,
            catalog_conflict_treatment: options.catalog_conflict_treatment,
            base: options.base,
        },
    )
    .map_err(to_napi_error)?;
    let mut report = no_mistakes::check_runner::json_value(&results);
    if let Some(observer) = observer {
        report["timings"] = serde_json::Value::Array(
            observer
                .snapshot()
                .timings
                .into_iter()
                .map(|entry| {
                    serde_json::json!({
                        "label": entry.label,
                        "durationMs": entry.duration.as_secs_f64() * 1000.0,
                        "parallel": entry.kind == no_mistakes::diagnostics::TimingKind::Parallel,
                    })
                })
                .collect(),
        );
    }
    to_pretty_json(&report)
}

#[cfg(test)]
#[path = "cli_parity_check_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "cli_parity_check_tests/ratchet.rs"]
mod ratchet_tests;

#[cfg(test)]
#[path = "cli_parity_check_tests/allow_shrink.rs"]
mod allow_shrink_tests;
