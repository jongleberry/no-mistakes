use super::{RuleCheck, Result, AnalysisDiagnostics, Options, RulePathFilter, GlobMatcher, effective_story_patterns, selected_components, HashSet, unsuppressed_component_keys, all_react_component_keys, reachable_story_files, namespace_import_findings, directly_covered_components, transitive_covered_components, colocated_test_covered_components, dynamic_or_mock_boundary_files, blank_allow_findings};

pub(super) fn check_rule(inputs: RuleCheck<'_>) -> Result<AnalysisDiagnostics> {
    let RuleCheck {
        session,
        root,
        project_root,
        config,
        rule,
        shared,
        resolver,
        inferred_roots,
        defer_suppression,
        sources,
    } = inputs;
    let opts: Options = rule.try_rule_options()?;
    let policy = config.effective_rule_analysis(rule)?;
    let low = policy.effort == crate::config::v2::Effort::Low;
    let mut inferred_roots = inferred_roots.cloned().unwrap_or_else(|| {
        if sources.inventory_is_complete() {
            sources.inferred_roots_for_projects(
                root,
                rule.projects
                    .iter()
                    .filter_map(|name| config.projects.get(name)),
            )
        } else {
            Default::default()
        }
    });
    let rule_filter = RulePathFilter::new_with_inferred(root, config, rule, &mut inferred_roots)?;
    let include = GlobMatcher::new(&opts.include)?;
    let exclude = GlobMatcher::new(&opts.exclude)?;
    let story_patterns = effective_story_patterns(root, project_root, config, &opts, sources);
    let stories = GlobMatcher::new(&story_patterns)?;
    let allow_files = GlobMatcher::new(opts.allow_files.keys())?;
    let selected_sources = super::super::source_failures::SourceFailures::new(shared);
    let catalog_sources = super::super::source_failures::SourceFailures::new(shared);
    let test_filter = crate::codebase::testing_analysis::test_filter::TestFileFilter::new(root, config);
    let (components, mut unanalyzable) = selected_components(
        root,
        project_root,
        shared,
        super::super::selection::SelectionOptions {
            options: &opts,
            defer_suppression,
            demand: Some((&selected_sources, &rule_filter, &allow_files)),
        },
        &include,
        &exclude,
        &test_filter,
    );
    let components = components
        .into_iter()
        .filter(|component| rule_filter.is_match(&component.file))
        .collect::<Vec<_>>();
    let component_keys: HashSet<String> = components.iter().map(|c| c.key.clone()).collect();
    let unsuppressed_component_keys = unsuppressed_component_keys(root, &components, shared);
    let all_component_keys = all_react_component_keys(project_root, shared);
    let story_files = reachable_story_files(
        project_root,
        shared,
        &stories,
        resolver,
        Some(&catalog_sources),
    );
    let (mut incomplete, mut story_errors) =
        super::super::diagnostics::malformed_stories(root, shared, &story_files, defer_suppression);
    let visible_error = super::super::diagnostics::visible_story_error(
        root,
        project_root,
        shared,
        &story_errors,
        &rule_filter,
        &allow_files,
    );
    unanalyzable.append(&mut story_errors);
    let mut namespace_findings =
        namespace_import_findings(root, project_root, shared, &story_files, resolver);
    let direct = directly_covered_components(
        project_root,
        shared,
        &story_files,
        resolver,
        &all_component_keys,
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
            &component_keys,
            Some(&catalog_sources),
        )
    };
    if opts.allow_colocated_tests {
        covered.extend(colocated_test_covered_components(shared, &components));
    }
    let needs_boundary = !catalog_sources.failed()
        && components.iter().any(|component| {
            !component.explicit
                && !covered.contains(&component.key)
                && !opts.allow_components.contains_key(&component.key)
                && !allow_files.is_match(&component.project_file)
        });
    let boundary_files = if low {
        Default::default()
    } else {
        dynamic_or_mock_boundary_files(
            project_root,
            shared,
            resolver,
            needs_boundary.then_some(&catalog_sources),
        )
    };
    incomplete |= catalog_sources.failed();
    let audits = super::allow::AllowAudits::new(
        root,
        config,
        rule,
        sources,
        &opts,
        &inferred_roots,
    )?;
    let mut findings = Vec::new();
    findings.append(&mut namespace_findings);
    let scope = super::super::findings::allow_scope(root, sources, &components);
    findings.extend(blank_allow_findings(root, project_root, &opts));
    let (component_findings, component_unanalyzable) = super::component_pass::component_findings(
        components,
        super::component_pass::ComponentSets {
            covered: &covered,
            boundary_files: &boundary_files,
            direct: &direct,
            unsuppressed_component_keys: &unsuppressed_component_keys,
        },
        &audits,
        super::component_pass::ComponentPassMode {
            incomplete,
            visible_error,
            low,
            unanalyzable_policy: policy.unanalyzable,
            defer_suppression,
        },
        session,
    );
    findings.extend(component_findings);
    unanalyzable.extend(component_unanalyzable);
    if policy.unanalyzable != no_mistakes_rule_kernel::file_diagnostics::Unanalyzable::Ignore {
        super::allow_finish::mark_unanalyzable_files(&audits, root, project_root, &unanalyzable, &rule_filter);
    }
    findings.extend(super::allow_finish::finish_findings(
        &audits,
        root,
        project_root,
        super::allow_finish::SelectorMatch {
            include: &include,
            include_empty: opts.include.is_empty(),
            exclude: &exclude,
        },
        &scope,
        &selected_sources,
        &catalog_sources,
    ));
    findings.retain(|finding| {
        finding.rule == crate::codebase::rules::allow_audit::RULE_ID
            || rule_filter.is_match(&crate::config::resolve(root, finding.file.as_ref()))
    });
    let mut diagnostics = AnalysisDiagnostics {
        findings,
        ..Default::default()
    };
    super::super::diagnostics::append_unanalyzable(
        &mut diagnostics,
        unanalyzable,
        root,
        project_root,
        &rule_filter,
        &allow_files,
        policy.unanalyzable,
    );
    selected_sources.finish(session)?;
    catalog_sources.finish(session)?;
    Ok(diagnostics)
}
