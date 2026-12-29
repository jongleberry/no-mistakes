use no_mistakes::codebase::check_facts::{
    collect_check_facts, configure_nextjs_caching_scope, CheckFactMap, CheckFactPlan,
    FamilyPathScope,
};
use no_mistakes::codebase::ts_resolver::normalize_path;
use no_mistakes::codebase::ts_source::discover_files;
use no_mistakes::config::v2::Effort;
use std::path::{Path, PathBuf};

fn resolve_under(root: &Path, rel: &str) -> PathBuf {
    no_mistakes_invocation::RepoPath::resolve_os_path(root, rel)
}

fn fixture(rel: &str) -> PathBuf {
    let base = resolve_under(Path::new(env!("CARGO_MANIFEST_DIR")), "../../test-cases");
    resolve_under(&base, rel)
}

fn applies(scope: &FamilyPathScope, path: &Path) -> bool {
    match scope {
        FamilyPathScope::All => true,
        FamilyPathScope::Only(paths) => paths.contains(path),
    }
}

#[test]
fn nextjs_scope_preserves_findings_and_exact_application_filters() {
    let root = normalize_path(&fixture("check-facts/family-scope-nextjs"));
    let files = discover_files(&root, &[]);
    let inferred = no_mistakes::codebase::config::InferredRoots::from_visible(&root, &files);
    let yml = resolve_under(&root, ".no-mistakes.yml");
    let config = no_mistakes::config::v2::load_v2_config(&root, Some(&yml)).unwrap();
    let full = CheckFactPlan {
        nextjs_caching: true,
        source: true,
        ..Default::default()
    };
    let mut scoped = full.clone();
    configure_nextjs_caching_scope(&root, &files, &config, &inferred, &mut scoped).unwrap();
    assert!(applies(
        &scoped.nextjs_caching_paths,
        &root.join("web/src/selected.ts")
    ));
    for rel in [
        "backend/excluded.ts",
        "web/other/excluded.ts",
        "web/src/project-excluded.ts",
        "web/src/generated/excluded.ts",
    ] {
        assert!(
            !applies(&scoped.nextjs_caching_paths, &root.join(rel)),
            "{rel}"
        );
    }
    for rel in ["web/src/disabled.ts", "web/src/skipped/selected.ts"] {
        assert!(
            applies(&scoped.nextjs_caching_paths, &root.join(rel)),
            "{rel}"
        );
    }
    let mut reverse = full.clone();
    reverse.include(scoped.clone());
    assert_eq!(reverse.nextjs_caching_paths, FamilyPathScope::All);
    let scoped_facts = collect_check_facts(&root, files.clone(), scoped.clone());
    let full_facts = collect_check_facts(&root, files, full.clone());
    let report = |facts: &CheckFactMap| {
        let diagnostics =
            no_mistakes_rules_web::nextjs_no_caching::diagnostics_with_facts_for_aggregate(
                &root, &config, facts, None, false,
            )
            .unwrap();
        (diagnostics.findings, diagnostics.advisories)
    };
    let (findings, advisories) = report(&scoped_facts);
    assert_eq!(findings.len(), 2);
    assert!(findings
        .iter()
        .any(|finding| finding.file == "web/src/selected.ts"));
    assert!(findings
        .iter()
        .any(|finding| finding.file == "web/src/skipped/selected.ts"));
    assert!(advisories.is_empty());
    assert_eq!((findings, advisories), report(&full_facts));
    // Unrestricted direct callers must widen a scoped merged plan in either order.
    scoped.include(full.clone());
    assert_eq!(scoped.nextjs_caching_paths, FamilyPathScope::All);
}

#[test]
fn nextjs_standalone_preserves_skipped_primary_file_behavior() {
    let root = fixture("check-facts/family-scope-nextjs");
    let findings = no_mistakes_core::codebase::rules::run_check(
        &root,
        Some(&resolve_under(&root, "graph.yml")),
        None,
    )
    .unwrap();
    let cache: Vec<_> = findings
        .iter()
        .filter(|finding| finding.rule == "nextjs-no-caching")
        .collect();
    assert_eq!(cache.len(), 1, "{cache:?}");
    assert!(!cache
        .iter()
        .any(|finding| finding.file == "web/src/skipped/selected.ts"));
}

#[test]
fn nextjs_effort_scopes_preserve_findings_and_suppression() {
    let root = normalize_path(&fixture("check-facts/family-scope-nextjs"));
    let files = discover_files(&root, &[]);
    let inferred = no_mistakes::codebase::config::InferredRoots::from_visible(&root, &files);
    let sources = no_mistakes::codebase::rules::source_store_for_files(&files);
    for (name, count, max, low) in [
        ("graph.yml", 2, true, false),
        ("low.yml", 2, false, true),
        ("mixed.yml", 3, true, true),
        ("low-empty.yml", 0, false, true),
    ] {
        let mut config =
            no_mistakes::config::v2::load_v2_config(&root, Some(&resolve_under(&root, name)))
                .unwrap();
        // Unprepared low requests intentionally retain max compatibility.
        no_mistakes::codebase::rules::analysis_policy::prepare_rule_analysis(
            &root,
            &mut config,
            &files,
            sources.as_ref(),
        )
        .unwrap();
        let mut plan = CheckFactPlan {
            source: true,
            ..Default::default()
        };
        no_mistakes::codebase::rules::nextjs_no_caching::configure_effort_plan(&config, &mut plan)
            .unwrap();
        assert_eq!(
            (plan.nextjs_caching, plan.nextjs_caching_low),
            (max, low),
            "{name}"
        );
        let full = collect_check_facts(&root, files.clone(), plan.clone());
        configure_nextjs_caching_scope(&root, &files, &config, &inferred, &mut plan).unwrap();
        assert!(!applies(
            &plan.nextjs_caching_paths,
            &root.join("web/src/generated/excluded.ts")
        ));
        assert_eq!(
            applies(
                &plan.nextjs_caching_paths,
                &root.join("backend/excluded.ts")
            ),
            name == "mixed.yml"
        );
        assert_eq!(
            applies(
                &plan.nextjs_caching_paths,
                &root.join("web/src/selected.ts")
            ),
            name != "low-empty.yml"
        );
        let scoped = collect_check_facts(&root, files.clone(), plan);
        let report = |facts: &CheckFactMap| {
            no_mistakes_rules_web::nextjs_no_caching::diagnostics_with_facts_for_aggregate(
                &root, &config, facts, None, false,
            )
            .unwrap()
        };
        let diagnostics = report(&scoped);
        let full_diagnostics = report(&full);
        let findings = &diagnostics.findings;
        assert_eq!(findings.len(), count, "{name}: {findings:?}");
        assert_eq!(findings, &full_diagnostics.findings, "{name}");
        assert_eq!(
            diagnostics.advisories, full_diagnostics.advisories,
            "{name}"
        );
        let advisory_files: Vec<_> = diagnostics
            .advisories
            .iter()
            .map(|f| f.file.as_str())
            .collect();
        let expected_advisories = if low && name != "low-empty.yml" {
            vec!["web/src/advisory.ts"]
        } else {
            vec![]
        };
        assert_eq!(advisory_files, expected_advisories, "{name}");
        assert!(!findings.iter().any(|f| f.file == "web/src/disabled.ts"));
    }
}

#[test]
fn nextjs_selection_preserves_diagnostics_across_efforts() {
    let root = normalize_path(&fixture("check-facts/family-scope-nextjs"));
    let mut files = discover_files(&root, &[]);
    files.sort();
    let inferred = no_mistakes::codebase::config::InferredRoots::from_visible(&root, &files);
    let sources = no_mistakes::codebase::rules::source_store_for_files(&files);
    for effort in [Effort::Max, Effort::Low] {
        for (name, findings) in [
            ("filtered-all.yml", 6),
            ("low.yml", 2),
            ("filtered-prefix.yml", 5),
        ] {
            let mut config =
                no_mistakes::config::v2::load_v2_config(&root, Some(&resolve_under(&root, name)))
                    .unwrap();
            config.effort_override = Some(effort);
            no_mistakes::codebase::rules::analysis_policy::prepare_rule_analysis(
                &root,
                &mut config,
                &files,
                sources.as_ref(),
            )
            .unwrap();
            let mut plan = CheckFactPlan {
                source: true,
                ..Default::default()
            };
            no_mistakes::codebase::rules::nextjs_no_caching::configure_effort_plan(
                &config, &mut plan,
            )
            .unwrap();
            let full = collect_check_facts(&root, files.clone(), plan.clone());
            configure_nextjs_caching_scope(&root, &files, &config, &inferred, &mut plan).unwrap();
            let scoped = collect_check_facts(&root, files.clone(), plan);
            let report = |facts: &CheckFactMap| {
                no_mistakes_rules_web::nextjs_no_caching::diagnostics_with_facts_for_aggregate(
                    &root, &config, facts, None, false,
                )
                .unwrap()
            };
            let actual = report(&scoped);
            let expected = report(&full);
            assert_eq!(actual.findings.len(), findings, "{name}: {effort:?}");
            assert_eq!(
                actual.advisories.len(),
                usize::from(effort == Effort::Low),
                "{name}"
            );
            assert_eq!(actual.findings, expected.findings);
            assert_eq!(actual.advisories, expected.advisories);
        }
    }
}
