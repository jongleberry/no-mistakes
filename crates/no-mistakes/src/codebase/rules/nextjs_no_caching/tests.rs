macro_rules! record_aggregate_scope_check {
    () => {
        tests::record_scope_check()
    };
}

thread_local! {
    static AGGREGATE_SCOPE_CHECKS: std::cell::Cell<usize> = const { std::cell::Cell::new(0) };
}

pub(super) fn record_scope_check() {
    AGGREGATE_SCOPE_CHECKS.with(|count| count.set(count.get() + 1));
}

fn take_scope_checks() -> usize {
    AGGREGATE_SCOPE_CHECKS.with(|count| count.replace(0))
}

use super::*;
use crate::codebase::check_facts::{
    collect_check_facts, CheckFactMap, CheckFactPlan, CheckFileFacts,
};
use crate::codebase::ts_source::FileIdMap;
use crate::config::v2::schema::{Project, ProjectType, RuleDef};
use crate::config::v2::{Effort, Unanalyzable};

fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/no-nextjs-caching/fixture")
}

fn check_with_facts(
    root: &Path,
    config: &NoMistakesConfig,
    facts: &CheckFactMap,
) -> anyhow::Result<Vec<RuleFinding>> {
    diagnostics_with_facts_for_aggregate(root, config, facts, None, false)
        .map(|diagnostics| diagnostics.findings)
}

pub(super) fn config() -> NoMistakesConfig {
    let mut config = NoMistakesConfig::default();
    config.projects.insert(
        "web".to_string(),
        Project {
            type_: Some(ProjectType::Nextjs),
            root: Some("web".to_string()),
            ..Default::default()
        },
    );
    config.rules.push(RuleDef {
        rule: RULE_ID.to_string(),
        projects: vec!["web".to_string()],
        ..Default::default()
    });
    config
}

#[test]
fn const_scope_ignores_records_when_no_scope_is_open() {
    let mut scopes = Vec::new();
    super::const_values::record_unknown(&mut scopes, "mode");
    super::const_values::pop_scope(&mut scopes);
    assert!(scopes.is_empty());
}

#[test]
fn reports_nextjs_cache_surfaces() {
    let root = fixture();
    let findings = check(&root, &config()).unwrap();
    let files: Vec<_> = findings
        .iter()
        .map(|finding| finding.file.as_str())
        .collect();

    assert_eq!(
        files,
        vec![
            "web/app/bad.ts",
            "web/app/bad.ts",
            "web/app/bad.ts",
            "web/app/directive.ts",
            "web/app/fetch-options.ts",
            "web/app/fetch-options.ts",
            "web/app/fetch-options.ts",
            "web/app/fetch-options.ts",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/app/static-keys/page.tsx",
            "web/next.config.ts",
            "web/next.config.ts",
            "web/next.config.ts",
        ]
    );
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("unstable_cache")));
    assert!(findings
        .iter()
        .any(|finding| finding.message.contains("force-cache")));
}

#[test]
fn allows_no_cache_forms_and_disable_comments() {
    let root = fixture();
    let findings = check(&root, &config()).unwrap();

    assert!(!findings
        .iter()
        .any(|finding| finding.file == "web/app/good.ts"));
    assert!(!findings
        .iter()
        .any(|finding| finding.file == "web/app/disabled.ts"));
    assert!(!findings
        .iter()
        .any(|finding| finding.file == "web/app/next-line-disabled.ts"));
    assert!(
        !findings
            .iter()
            .any(|finding| finding.file == "web/app/static-key-limits/page.tsx"),
        "{findings:?}"
    );
}

#[test]
fn generic_runner_checks_nextjs_caching() {
    let root = fixture();
    let findings =
        crate::codebase::rules::run_check(&root, Some(&root.join("valid-only.yml")), None).unwrap();

    assert_eq!(
        findings.len(),
        21,
        "{:?}",
        findings
            .iter()
            .map(|finding| format!("{}:{} {}", finding.file, finding.line, finding.message))
            .collect::<Vec<_>>()
    );
}

#[test]
fn fact_runner_checks_nextjs_caching() {
    let root = fixture();
    let files = crate::codebase::ts_source::discover_files(&root, &[]);
    let facts = crate::codebase::check_facts::collect_check_facts(
        &root,
        files,
        crate::codebase::check_facts::CheckFactPlan {
            source: true,
            nextjs_caching: true,
            ..Default::default()
        },
    );
    let findings = crate::codebase::rules::run_check_with_facts(
        &root,
        Some(&root.join("valid-only.yml")),
        None,
        &facts,
    )
    .unwrap();

    assert_eq!(findings.len(), 21);
}

#[test]
fn fact_runner_ignores_missing_facts_outside_target_roots() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture());
    let outside = root.join("other/app/bad.ts");
    let facts = CheckFactMap {
        files: vec![outside.clone()],
        ts: FileIdMap::from([(outside, std::sync::Arc::new(CheckFileFacts::default()))]),
        ..Default::default()
    };
    let findings = check_with_facts(&root, &config(), &facts).unwrap();

    assert!(findings.is_empty());
}

#[test]
fn fact_runner_requires_source_and_cache_facts_for_target_files() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture());
    let inside = root.join("web/app/bad.ts");
    let missing_source = CheckFactMap {
        files: vec![inside.clone()],
        ts: FileIdMap::from([(
            inside.clone(),
            std::sync::Arc::new(CheckFileFacts::default()),
        )]),
        ..Default::default()
    };
    let err = check_with_facts(&root, &config(), &missing_source).unwrap_err();
    assert!(err.to_string().contains("requires source facts"), "{err:?}");

    let missing_cache = CheckFactMap {
        files: vec![inside.clone()],
        ts: FileIdMap::from([(
            inside,
            CheckFileFacts {
                source: Some("export const value = 1".into()),
                ..Default::default()
            }
            .into(),
        )]),
        ..Default::default()
    };
    let err = check_with_facts(&root, &config(), &missing_cache).unwrap_err();
    assert!(
        err.to_string().contains("requires Next.js caching facts"),
        "{err:?}"
    );
}

#[test]
fn direct_runner_ignores_unreadable_and_unparseable_files() {
    let root = crate::codebase::ts_resolver::normalize_path(&fixture());
    let findings = check_files(
        &root,
        &config(),
        &[
            root.join("web/app/missing.ts"),
            root.join("web/app/invalid.ts"),
        ],
    )
    .unwrap();

    assert!(findings.is_empty());
}

#[test]
fn fact_runner_reports_invalid_rule_include_globs() {
    let root = fixture();
    let mut config = config();
    config.rules[0].include = vec!["[".to_string()];

    let error = check_with_facts(&root, &config, &CheckFactMap::default()).unwrap_err();

    assert!(
        error
            .to_string()
            .contains("rule `nextjs-no-caching` include contains invalid glob"),
        "{error:#}"
    );
}

fn prepared_empty_facts(
    effort: Effort,
    names: &[&str],
) -> (PathBuf, NoMistakesConfig, CheckFactMap) {
    let root = crate::codebase::ts_resolver::normalize_path(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../test-cases/codebase-analysis/no-nextjs-caching/empty-facts"),
    );
    let files = names.iter().map(|name| root.join(name)).collect::<Vec<_>>();
    let mut config =
        crate::config::v2::load_v2_config(&root, Some(&root.join("normal.yml"))).unwrap();
    config.effort_override = Some(effort);
    let sources = crate::codebase::rules::source_store_for_files(&files);
    crate::codebase::rules::analysis_policy::prepare_rule_analysis(
        &root,
        &mut config,
        &files,
        &sources,
    )
    .unwrap();
    let mut plan = CheckFactPlan {
        source: true,
        ..Default::default()
    };
    configure_effort_plan(&config, &mut plan).unwrap();
    let facts = collect_check_facts(&root, files, plan);
    (root, config, facts)
}

#[test]
fn complete_empty_facts_skip_aggregate_scope_checks() {
    for effort in [Effort::Max, Effort::Low] {
        let (root, config, facts) = prepared_empty_facts(effort, &["empty.ts", "disabled.ts"]);
        for defer in [false, true] {
            take_scope_checks();
            let report =
                diagnostics_with_facts_for_aggregate(&root, &config, &facts, None, defer).unwrap();
            assert!(report.findings.is_empty() && report.advisories.is_empty());
            // Count actual scope evaluations, not a duplicate eligibility predicate.
            assert_eq!(take_scope_checks(), 0, "{effort:?}, deferred={defer}");
        }
        let mut invalid = config;
        invalid.rules[0].include = vec!["[".into()];
        let error = diagnostics_with_facts_for_aggregate(&root, &invalid, &facts, None, false)
            .err()
            .unwrap();
        assert!(error.to_string().contains("invalid glob"));
    }
}

#[test]
fn empty_fact_fast_path_preserves_missing_source_and_projection_errors() {
    for effort in [Effort::Max, Effort::Low] {
        for missing_source in [false, true] {
            let (root, config, mut facts) = prepared_empty_facts(effort, &["empty.ts"]);
            let file =
                std::sync::Arc::get_mut(facts.ts.get_mut(&root.join("empty.ts")).unwrap()).unwrap();
            if missing_source {
                file.source = None;
            } else if effort == Effort::Low {
                file.nextjs_caching_low = None;
            } else {
                file.nextjs_caching = None;
            }
            for defer in [false, true] {
                let error =
                    diagnostics_with_facts_for_aggregate(&root, &config, &facts, None, defer)
                        .err()
                        .unwrap();
                let expected = if missing_source {
                    "requires source facts"
                } else {
                    "requires Next.js caching facts"
                };
                assert!(error.to_string().contains(expected), "{error}");
            }
        }
    }
}

#[test]
fn nonempty_low_unanalyzable_facts_keep_scope_checks_even_when_ignored() {
    for policy in [Unanalyzable::Ignore, Unanalyzable::Advise] {
        let (root, mut config, facts) = prepared_empty_facts(Effort::Low, &["uncertain.ts"]);
        config.rules[0].options["unanalyzable"] = serde_yaml::to_value(policy).unwrap();
        let files = facts.files().to_vec();
        let sources = crate::codebase::rules::source_store_for_files(&files);
        crate::codebase::rules::analysis_policy::prepare_rule_analysis(
            &root,
            &mut config,
            &files,
            &sources,
        )
        .unwrap();
        assert!(!facts
            .ts
            .values()
            .next()
            .unwrap()
            .nextjs_caching_low
            .as_ref()
            .unwrap()
            .is_empty());
        for defer in [false, true] {
            take_scope_checks();
            let report =
                diagnostics_with_facts_for_aggregate(&root, &config, &facts, None, defer).unwrap();
            assert_eq!(take_scope_checks(), 1);
            assert!(report.findings.is_empty());
            assert_eq!(
                report.advisories.len(),
                usize::from(policy == Unanalyzable::Advise)
            );
        }
    }
}

#[test]
fn saved_shadowing_scopes_preserve_only_visible_const_findings() {
    let mut failures = Vec::new();
    for case in [
        "catch",
        "declarations",
        "var",
        "loops",
        "switch",
        "parameters",
    ] {
        let path = fixture()
            .with_file_name("shadowing")
            .join(format!("{case}.ts"));
        let source = std::fs::read_to_string(&path).unwrap();
        let expected: Vec<_> = source
            .lines()
            .enumerate()
            .filter_map(|(index, line)| line.contains("// finding").then_some(index + 1))
            .collect();
        let findings = extract(&path, &source).unwrap();
        let actual: Vec<_> = findings.iter().map(|finding| finding.line).collect();
        if actual != expected {
            failures.push(format!("{case}: actual={actual:?}, expected={expected:?}"));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
