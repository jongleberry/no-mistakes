fn collect_lazy_file_facts(
    path: &Path,
    fact_source: LazyImportFacts<'_>,
    session: &crate::codebase::analysis_session::AnalysisSession,
) -> TsFileFacts {
    let source_result = match fact_source.sources {
        Some(sources) => sources.read_source_path(path).map_err(|error| error.to_string()),
        None => session.read_source(path).map_err(|error| error.to_string()),
    };
    let source = match source_result {
        Ok(source) => source,
        Err(error) => {
            return TsFileFacts {
                parse_error: Some(format!("failed to read {}: {error}", path.display())),
                ..TsFileFacts::default()
            };
        }
    };
    let stored = fact_source.collect_plan.source.then(|| Arc::clone(&source));
    let parsed = if let Some(proj) =
        crate::codebase::ts_source::facts::collect::components::script(path, &source)
    {
        let projected = Arc::<str>::from(proj.text);
        session.with_recovered_component_program(path, &projected, proj.jsx, proj.allow_return, |program, parsed, error| {
            let mut facts = crate::codebase::ts_source::facts::collect_file_facts_from_program(
                path, fact_source.collect_plan, fact_source.context, parsed, program, None, stored.clone(),
            );
            facts.component_scripts = proj.scripts;
            if facts.component_resource_gap.is_none() {
                facts.component_resource_gap = proj.gap.or(error);
            }
            facts
        })
    } else {
        session.with_recovered_program_status(path, &source, |program, parsed, error, panicked| {
            let mut facts = crate::codebase::ts_source::facts::collect_file_facts_from_program(
                path, fact_source.collect_plan, fact_source.context, parsed, program, error, stored.clone(),
            );
            facts.fatal_parse_error = panicked;
            facts
        })
    };
    match parsed {
        Ok(facts) => facts,
        Err(error) => TsFileFacts {
            parse_error: Some(error.to_string()),
            ..TsFileFacts::default()
        },
    }
}
