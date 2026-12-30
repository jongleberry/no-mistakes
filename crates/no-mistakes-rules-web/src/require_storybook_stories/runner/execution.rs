use super::super::{
    diagnostics, findings, selection::SelectionOptions, skipped::SkippedStories,
    source_failures::SourceFailures, wrapped::WrappedComponents,
};
use super::{
    all_react_component_keys, allow, colocated_test_covered_components,
    directly_covered_components, effective_story_patterns, namespace_import_findings,
    reachable_story_files, selected_components, stale_or_blank_allow_findings,
    transitive_covered_components, uncovered, unsuppressed_component_keys, AnalysisDiagnostics,
    GlobMatcher, HashSet, Options, Result, RuleCheck, RulePathFilter,
};
use no_mistakes_core::config::{resolve, v2::Effort};

pub(super) fn check_rule(req: RuleCheck<'_>) -> Result<AnalysisDiagnostics> {
    let (root, project_root, config, rule) = (req.root, req.project_root, req.config, req.rule);
    let (shared, sources) = (req.shared, req.sources);
    let opts: Options = rule.try_rule_options()?;
    let policy = config.effective_rule_analysis(rule)?;
    let low = policy.effort == Effort::Low;
    let mut inferred = super::inferred_roots(root, config, rule, sources, req.inferred_roots);
    let rule_filter = RulePathFilter::new_with_inferred(root, config, rule, &mut inferred)?;
    let include = GlobMatcher::new(&opts.include)?;
    let exclude = GlobMatcher::new(&opts.exclude)?;
    let stories = GlobMatcher::new(&effective_story_patterns(
        root,
        project_root,
        config,
        &opts,
        sources,
    ))?;
    let allow_files = GlobMatcher::new(opts.allow_files.keys())?;
    let selected_sources = SourceFailures::new(shared);
    let catalog_sources = SourceFailures::new(shared);
    let test_filter = super::story_filter(root, config, shared, sources, req.session);
    let wrapped = WrappedComponents::find(
        root,
        project_root,
        shared,
        req.resolvers.component,
        req.wrapper_index,
    );
    let (components, mut unanalyzable) = selected_components(
        root,
        project_root,
        shared,
        SelectionOptions {
            options: &opts,
            wrapped: &wrapped,
            defer_suppression: req.defer_suppression,
            demand: Some((&selected_sources, &rule_filter, &allow_files)),
        },
        &include,
        &exclude,
        &test_filter,
    );
    let components: Vec<_> = components
        .into_iter()
        .filter(|component| rule_filter.is_match(&component.file))
        .collect();
    let component_keys: HashSet<String> = components.iter().map(|comp| comp.key.clone()).collect();
    let unsuppressed = unsuppressed_component_keys(root, &components, shared);
    let all_keys =
        wrapped.with_declared(all_react_component_keys(project_root, shared), project_root);
    let story_files = reachable_story_files(
        project_root,
        shared,
        &stories,
        req.resolvers.story,
        Some(&catalog_sources),
    );
    let (failed_story, mut story_errors) =
        diagnostics::malformed_stories(root, shared, &story_files, req.defer_suppression);
    let visible_error = diagnostics::visible_story_error(
        root,
        project_root,
        shared,
        &story_errors,
        &rule_filter,
        &allow_files,
    );
    unanalyzable.append(&mut story_errors);
    let mut found = namespace_import_findings(
        root,
        project_root,
        shared,
        &story_files,
        req.resolvers.story,
    );
    let direct = directly_covered_components(
        project_root,
        shared,
        &story_files,
        req.resolvers,
        &all_keys,
        Some(&catalog_sources),
    );
    let mut covered = if low {
        direct.clone()
    } else {
        transitive_covered_components(
            root,
            project_root,
            shared,
            &direct,
            (&component_keys, &all_keys),
            req.resolvers.component,
            Some(&catalog_sources),
        )
    };
    if opts.allow_colocated_tests {
        covered.extend(colocated_test_covered_components(shared, &components));
    }
    let boundary_files = super::boundary_files(
        &req,
        low,
        &components,
        &covered,
        (&opts, &allow_files),
        &catalog_sources,
    );
    let incomplete_file = failed_story.map(|path| (path, true)).or_else(|| {
        catalog_sources
            .first_failed_file()
            .map(|path| (path, false))
    });
    let in_scope = |file: &str| rule_filter.is_match(&resolve(root, file.as_ref()));
    found.retain(|finding| in_scope(&finding.file));
    found.extend(allow::missing_findings(
        root,
        project_root,
        config,
        rule,
        sources,
        &opts,
        (&include, &exclude, &inferred),
    ));
    let scope = findings::allow_scope(root, sources, &components);
    found.extend(stale_or_blank_allow_findings(
        root,
        project_root,
        &opts,
        &unsuppressed,
        (
            &allow::config_entries(root, config, sources, rule),
            &in_scope,
        ),
        shared,
        Some((&scope, &selected_sources, &catalog_sources)),
    ));
    let report = uncovered::report(
        components,
        uncovered::Exemptions {
            covered: &covered,
            direct: &direct,
            boundary_files: &boundary_files,
            allow_components: &opts.allow_components,
            allow_files: &allow_files,
        },
        uncovered::Evidence {
            root,
            session: req.session,
            shared,
            defer_suppression: req.defer_suppression,
            low,
            has_direct: !direct.is_empty(),
            incomplete_file: incomplete_file
                .as_ref()
                .map(|(path, is_story)| (path.as_path(), *is_story)),
            visible_error,
            wrapped: &wrapped,
        },
        || {
            SkippedStories::find(
                (root, project_root),
                &config.filesystem.skip_directories,
                &stories,
                shared,
                sources,
            )
        },
    );
    found.extend(report.findings);
    unanalyzable.extend(report.unanalyzable);
    let mut diag = AnalysisDiagnostics {
        findings: found,
        ..Default::default()
    };
    diagnostics::append_unanalyzable(
        &mut diag,
        unanalyzable,
        root,
        project_root,
        &rule_filter,
        &allow_files,
        policy.unanalyzable,
    );
    selected_sources.finish(req.session)?;
    catalog_sources.finish(req.session)?;
    Ok(diag)
}
