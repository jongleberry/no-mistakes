use super::*;
use crate::codebase::check_facts::{
    collect_check_facts_with_graph_files_playwright_and_sources, CheckFactPlan,
};
use crate::codebase::dependencies::graph::TsFactLookup;
use crate::config::v2::{EffectiveRuleAnalysis, Unanalyzable};
use no_mistakes_rule_kernel::finding::RuleFinding;

const ADOPTERS: &[RuleEffortSupport] = &[RuleEffortSupport {
    rule: "test-effort-adopter",
    partners: &["test-partner"],
    partner_scope: file_only_scope,
}];
fn file_only_scope(_: &RuleDef, partner: &RuleDef) -> bool {
    partner.tests == Default::default()
        && partner.options.as_mapping().is_none_or(|options| {
            options.keys().all(|key| {
                matches!(
                    key.as_str(),
                    Some("include" | "exclude" | "effort" | "unanalyzable" | "unanalyzableSql")
                )
            })
        })
}
fn fixture() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/rule-analysis-policy/fixture")
}
fn authored_config(root: &Path, name: &str) -> NoMistakesConfig {
    let source = std::fs::read_to_string(root.join(name)).unwrap();
    serde_yaml::from_str(&source).unwrap()
}

fn prepare(name: &str, support: &[RuleEffortSupport]) -> NoMistakesConfig {
    let root = fixture();
    let mut config = authored_config(&root, name);
    let mut files = vec![root.join("src/covered.ts"), root.join("src/outside.ts")];
    if name == "suppressed.yml" {
        files.extend(
            [
                "suppressed-file.ts",
                "suppressed-line.ts",
                "suppressed-next.ts",
            ]
            .map(|name| root.join("src").join(name)),
        );
    }
    let sources = super::super::source_store_for_files(&files);
    prepare_rule_analysis_with_support(&root, &mut config, &files, &sources, support).unwrap();
    config
}

const PARTNER_NOTE: &str = "test-partner: requested effort low; effective effort max because this rule has no low implementation";
const ADOPTER_FALLBACK: &str = "test-effort-adopter: effort low requires enabled partner `test-partner` covering this application's scope; falling back to max";
fn assert_partner_fallback(config: &NoMistakesConfig) {
    assert_eq!(
        config.analysis_fallbacks,
        vec![AnalysisFallback {
            rule: "test-effort-adopter".into(),
            partner: "test-partner".into(),
            requested: Effort::Low,
            effective: Effort::Max,
        }]
    );
}

#[test]
fn low_adopter_requires_union_of_enabled_partner_scopes() {
    let config = prepare("covered.yml", ADOPTERS);
    assert_eq!(
        config.effective_rule_analysis(&config.rules[0]).unwrap(),
        EffectiveRuleAnalysis {
            effort: Effort::Low,
            unanalyzable: Unanalyzable::Advise,
        }
    );
    assert_eq!(config.analysis_warnings, [PARTNER_NOTE, PARTNER_NOTE]);
    assert!(config.analysis_fallbacks.is_empty());
    for name in ["missing.yml", "outside.yml"] {
        let config = prepare(name, ADOPTERS);
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            Effort::Max
        );
        let expected = if name == "missing.yml" {
            vec![ADOPTER_FALLBACK]
        } else {
            vec![ADOPTER_FALLBACK, PARTNER_NOTE]
        };
        assert_eq!(config.analysis_warnings, expected, "{name}");
        assert_partner_fallback(&config);
    }
}

#[test]
fn non_adopters_report_requested_low_while_defaults_stay_quiet() {
    let config = prepare("covered.yml", &[]);
    assert_eq!(
        config
            .effective_rule_analysis(&config.rules[0])
            .unwrap()
            .effort,
        Effort::Max
    );
    assert_eq!(config.analysis_warnings, [
        "selected-application: requested effort low; effective effort max because this rule has no low implementation",
        PARTNER_NOTE,
        PARTNER_NOTE,
    ]);
    assert!(config.analysis_fallbacks.is_empty());
    let config = prepare("default.yml", ADOPTERS);
    assert!(config.analysis_warnings.is_empty());
    assert!(config.analysis_fallbacks.is_empty());
}

#[test]
fn partner_options_filters_and_project_roots_are_enforced() {
    let config = prepare("option-filters.yml", ADOPTERS);
    assert_eq!(
        config
            .effective_rule_analysis(&config.rules[0])
            .unwrap()
            .effort,
        Effort::Low
    );
    assert_eq!(config.analysis_warnings, [PARTNER_NOTE]);
    assert!(config.analysis_fallbacks.is_empty());
    let config = prepare("wrong-project.yml", ADOPTERS);
    assert_eq!(
        config
            .effective_rule_analysis(&config.rules[0])
            .unwrap()
            .effort,
        Effort::Max
    );
    assert_eq!(config.analysis_warnings, [ADOPTER_FALLBACK, PARTNER_NOTE]);
    assert_partner_fallback(&config);
}

fn run_adopter(config: &mut NoMistakesConfig) -> (AnalysisDiagnostics, usize) {
    let root = fixture();
    let path = root.join("src/adopter.ts");
    let files = vec![path.clone()];
    let sources = super::super::source_store_for_files(&files);
    prepare_rule_analysis_with_support(&root, config, &files, &sources, ADOPTERS).unwrap();
    let policy = config.effective_rule_analysis(&config.rules[0]).unwrap();
    let plan = CheckFactPlan {
        graph: crate::codebase::ts_source::facts::TsFactPlan {
            function_calls: true,
            value_flow: policy.effort == Effort::Max,
            ..Default::default()
        },
        ..Default::default()
    };
    let facts = collect_check_facts_with_graph_files_playwright_and_sources(
        &root,
        files,
        Vec::new(),
        plan,
        None,
        sources.clone(),
    );
    let ts = facts.get_ts_facts(&path).unwrap();
    assert_eq!(facts.stats.files_parsed, 1);
    assert_eq!(sources.physical_read_count(), 1);
    let mut diagnostics = AnalysisDiagnostics::default();
    for call in ts
        .function_calls()
        .iter()
        .filter(|call| call.callee == "inspect")
    {
        let message = match call.static_arg.as_deref() {
            Some("allowed") => continue,
            Some(_) => "the literal is forbidden",
            None => "pass a literal directly instead of calling a helper",
        };
        let finding = RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: "test-effort-adopter".into(),
            file: "src/adopter.ts".into(),
            line: call.line as usize,
            message: message.into(),
            import: None,
            target: None,
        };
        if call.static_arg.is_some() {
            diagnostics.findings.push(finding);
        } else {
            diagnostics.unanalyzable(policy.unanalyzable, finding);
        }
    }
    (diagnostics, ts.value_flow.calls.len())
}

#[test]
fn real_test_adopter_judges_literals_and_routes_unsupported_shapes() {
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let mut config = prepare("covered.yml", ADOPTERS);
        // The saved consumer is the complete scope for this invocation.
        config.rules[0].include = vec!["src/adopter.ts".into()];
        config.rules[1].include = config.rules[0].include.clone();
        config.rules[0].options["unanalyzable"] = serde_yaml::to_value(policy).unwrap();
        let (diagnostics, deep_calls) = run_adopter(&mut config);
        assert_eq!(
            deep_calls, 0,
            "low must omit value-flow before the fact pass"
        );
        assert_eq!(diagnostics.findings[0].line, 4);
        assert_eq!(diagnostics.findings[0].message, "the literal is forbidden");
        assert!(diagnostics.has_failures(), "supported shapes remain judged");
        assert_eq!(
            diagnostics.findings.len(),
            1 + usize::from(policy == Unanalyzable::Report)
        );
        assert_eq!(
            diagnostics.advisories.len(),
            usize::from(policy == Unanalyzable::Advise)
        );
        for finding in diagnostics
            .findings
            .iter()
            .chain(&diagnostics.advisories)
            .filter(|finding| finding.line == 5)
        {
            assert!(finding.message.contains("pass a literal directly"));
        }
    }
    let mut config = prepare("missing.yml", ADOPTERS);
    let (_, deep_calls) = run_adopter(&mut config);
    assert!(
        deep_calls >= 3,
        "partner fallback must request max fact demand"
    );
    assert_eq!(config.analysis_warnings.len(), 1);
}

#[test]
fn unsupported_only_diagnostics_advise_without_failing_and_ignore_without_output() {
    // Use the actual unsupported-site diagnostic from the prepared saved rule.
    let mut config = prepare("covered.yml", ADOPTERS);
    config.rules[0].include = vec!["src/adopter.ts".into()];
    config.rules[1].include = config.rules[0].include.clone();
    let (diagnostics, _) = run_adopter(&mut config);
    let residual = diagnostics.advisories.into_iter().next().unwrap();
    for (policy, advisory_count) in [(Unanalyzable::Advise, 1), (Unanalyzable::Ignore, 0)] {
        let mut output = AnalysisDiagnostics::default();
        output.unanalyzable(policy, residual.clone());
        assert!(!output.has_failures());
        assert_eq!(output.advisories.len(), advisory_count);
    }
}

#[test]
fn unknown_semantic_partner_scope_and_suppressions_fall_back_before_facts() {
    for name in ["semantic-scope.yml", "suppressed.yml"] {
        let config = prepare(name, ADOPTERS);
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            Effort::Max
        );
        assert_eq!(config.analysis_warnings, [ADOPTER_FALLBACK, PARTNER_NOTE]);
        assert_partner_fallback(&config);
    }
}

#[test]
fn partner_validation_reads_sources_only_when_low_is_effective() {
    let root = fixture();
    let files = [root.join("src/covered.ts"), root.join("src/outside.ts")];
    for (name, override_effort, expected_reads) in [
        ("default.yml", None, 0),
        ("covered.yml", Some(Effort::Max), 0),
        ("covered.yml", None, 2),
    ] {
        let mut config = authored_config(&root, name);
        config.effort_override = override_effort;
        let sources = super::super::source_store_for_files(&files);
        prepare_rule_analysis_with_support(&root, &mut config, &files, &sources, ADOPTERS).unwrap();
        assert_eq!(sources.physical_read_count(), expected_reads, "{name}");
    }
}

#[test]
fn every_relevant_partner_suppression_form_disables_the_low_assumption() {
    let root = fixture();
    for name in [
        "suppressed-file.ts",
        "suppressed-line.ts",
        "suppressed-next.ts",
    ] {
        let mut config = authored_config(&root, "suppressed.yml");
        let files = [root.join("src").join(name)];
        let sources = super::super::source_store_for_files(&files);
        prepare_rule_analysis_with_support(&root, &mut config, &files, &sources, ADOPTERS).unwrap();
        assert_eq!(
            config
                .effective_rule_analysis(&config.rules[0])
                .unwrap()
                .effort,
            Effort::Max,
            "{name}"
        );
        assert_eq!(config.analysis_warnings, [ADOPTER_FALLBACK, PARTNER_NOTE]);
        assert_partner_fallback(&config);
        assert_eq!(sources.physical_read_count(), 1);
    }
}

#[test]
fn rejects_invalid_analysis_and_filter_options() {
    let root = fixture();
    let files = [root.join("src/covered.ts")];
    let sources = super::super::source_store_for_files(&files);

    for yaml in [
        "rules:\n  - rule: test-effort-adopter\n    options:\n      effort: bogus\n",
        "rules:\n  - rule: test-effort-adopter\n    include: ['[']\n    options:\n      effort: low\n",
        "rules:\n  - rule: test-effort-adopter\n    options:\n      effort: low\n      include: 42\n",
        "rules:\n  - rule: test-effort-adopter\n    options:\n      effort: low\n      include: ['[']\n",
        "rules:\n  - rule: test-effort-adopter\n    options:\n      effort: low\n      exclude: 42\n",
        "rules:\n  - rule: test-effort-adopter\n    options:\n      effort: low\n      exclude: ['[']\n",
        "rules:\n  - rule: test-effort-adopter\n    scope: repository\n    options:\n      effort: low\n  - rule: test-partner\n    scope: repository\n    options:\n      include: 42\n",
    ] {
        let mut config: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(
            prepare_rule_analysis_with_support(&root, &mut config, &files, &sources, ADOPTERS)
                .is_err(),
            "{yaml}"
        );
    }
}
