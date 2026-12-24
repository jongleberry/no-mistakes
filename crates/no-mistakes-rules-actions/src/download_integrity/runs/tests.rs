use super::{check_workflow, AnalysisDiagnostics, Policy, Unanalyzable};
use crate::download_integrity::{
    assign, compile_hosts, gha_kind, judge, test_adapters, Options, SkipAnnotationScope,
};
use std::path::PathBuf;

fn check_source_low(
    rel: &str,
    source: &str,
    hosts: &[String],
    helpers: &[String],
    policy: Unanalyzable,
) -> AnalysisDiagnostics {
    let Some(action) = gha_kind(rel) else {
        return AnalysisDiagnostics::default();
    };
    let Ok(value) = serde_yaml::from_str(source.trim_start_matches('\u{feff}')) else {
        return AnalysisDiagnostics::default();
    };
    check_workflow(
        rel,
        source,
        &value,
        action,
        &Policy {
            hosts,
            helpers,
            low: Some(policy),
            unanalyzable: policy,
            strict: false,
            skip_scope: SkipAnnotationScope::Step,
        },
    )
}
const WORKFLOW: &str = ".github/workflows/ci.yml";

fn fixture_root(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/github-actions-download-integrity/fixture")
        .join(name)
}

fn source(name: &str) -> String {
    std::fs::read_to_string(fixture_root(name).join(WORKFLOW)).unwrap()
}

fn hosts() -> Vec<String> {
    compile_hosts(&Options::default()).unwrap()
}

#[test]
fn low_bypasses_assignment_expansion_but_max_still_recovers_the_url() {
    let workflow: serde_yaml::Value = serde_yaml::from_str(&source("fail")).unwrap();
    let script = workflow["jobs"]["build"]["steps"][2]["run"]
        .as_str()
        .unwrap();
    let before = assign::probe::count();
    let binding_reads = assign::probe::binding_scans();
    let low = test_adapters::download_hits_low(script, &[]);
    assert_eq!(assign::probe::count(), before);
    assert_eq!(assign::probe::binding_scans(), binding_reads);
    assert_eq!(low.len(), 1);
    assert!(low[0].unanalyzable);
    assert_eq!(low[0].url, "$BASE_URL/b.tgz");

    let max = test_adapters::download_hits(script, &[]);
    assert_eq!(assign::probe::count(), before + 1);
    assert_eq!(assign::probe::binding_scans(), binding_reads + 1);
    assert_eq!(max.len(), 1);
    assert!(!max[0].unanalyzable);
    assert_eq!(max[0].url, "https://example.invalid/b.tgz");
}

#[test]
fn low_routes_expansions_and_dynamic_paths_without_reclassifying_literal_findings() {
    let source = source("fail");
    let max = test_adapters::check_source(WORKFLOW, &source, &hosts(), &[]);
    let report = check_source_low(WORKFLOW, &source, &hosts(), &[], Unanalyzable::Report);
    let shapes: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| finding.message.contains("unanalyzable at effort low"))
        .cloned()
        .collect();
    assert_eq!(shapes.len(), 5, "{:?}", report.findings);
    let literal: Vec<_> = report
        .findings
        .iter()
        .filter(|finding| !shapes.contains(finding))
        .cloned()
        .collect();
    for finding in &literal {
        assert!(max.contains(finding), "literal max parity: {finding:?}");
    }
    for policy in [Unanalyzable::Advise, Unanalyzable::Ignore] {
        let result = check_source_low(WORKFLOW, &source, &hosts(), &[], policy);
        assert_eq!(result.findings, literal);
        if policy == Unanalyzable::Advise {
            assert_eq!(result.advisories, shapes);
        } else {
            assert!(result.advisories.is_empty());
        }
    }
}

#[test]
fn low_keeps_literal_trust_checksum_verification_and_skip_proofs() {
    let source = source("pass");
    assert!(test_adapters::check_source(WORKFLOW, &source, &hosts(), &[]).is_empty());
    let low = check_source_low(WORKFLOW, &source, &hosts(), &[], Unanalyzable::Advise);
    assert!(low.findings.is_empty(), "{:?}", low.findings);
    // Max resolves this trusted-host assignment; low reports only the unknown URL shape.
    assert_eq!(low.advisories.len(), 1, "{:?}", low.advisories);
    assert!(low.advisories[0]
        .message
        .contains("$BASE_URL/repos/example/tool"));
    assert!(low.advisories[0]
        .message
        .contains("inline a literal HTTP(S) URL"));
}

#[test]
fn command_alias_diagnostics_name_the_direct_call_rewrite() {
    let result = check_source_low(
        WORKFLOW,
        &source("effort-argv"),
        &hosts(),
        &[],
        Unanalyzable::Advise,
    );
    assert!(result.advisories.iter().any(|row| row
        .message
        .contains("downloader command is unanalyzable at effort low")
        && row.message.contains("directly")));
}

#[test]
fn trusted_command_alias_adds_uncertainty_without_changing_definite_findings() {
    let workflow = ".github/workflows/trusted-alias-subset.yml";
    let source = std::fs::read_to_string(fixture_root("effort-argv").join(workflow)).unwrap();
    let max = test_adapters::check_source(workflow, &source, &hosts(), &[]);
    let low = check_source_low(workflow, &source, &hosts(), &[], Unanalyzable::Report);
    assert_eq!(max.len(), 1, "{max:?}");
    assert_eq!(low.findings.len(), 2, "{:?}", low.findings);
    assert!(low.advisories.is_empty());
    let definite: Vec<_> = low
        .findings
        .iter()
        .filter(|finding| !finding.message.contains("unanalyzable at effort low"))
        .cloned()
        .collect();
    assert_eq!(definite, max);
    let shapes: Vec<_> = low
        .findings
        .iter()
        .filter(|finding| finding.message.contains("unanalyzable at effort low"))
        .collect();
    assert_eq!(shapes.len(), 1);
    assert!(shapes[0].message.contains("step 2 downloader command"));
    assert!(shapes[0].message.contains("call `curl` directly"));
    assert!(shapes[0]
        .message
        .contains("literal HTTP(S) URL arguments instead of a command alias"));
    assert!(max
        .iter()
        .all(|finding| !finding.message.contains("step 2 ")));

    // The URL is literal and trusted; only the command alias makes low uncertain.
    let parsed: serde_yaml::Value = serde_yaml::from_str(&source).unwrap();
    let script = parsed["jobs"]["verify"]["steps"][1]["run"]
        .as_str()
        .unwrap();
    let raw = test_adapters::download_hits_low(script, &[]);
    assert_eq!(raw.len(), 1);
    assert!(raw[0].indirect_command && raw[0].unanalyzable);
    assert_eq!(raw[0].url, "https://api.github.com/repos/example/project");
}

fn argv_script(name: &str) -> String {
    let workflow: serde_yaml::Value = serde_yaml::from_str(&source("effort-argv")).unwrap();
    workflow["jobs"]["verify"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|step| step["name"].as_str() == Some(name))
        .unwrap()["run"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn low_proves_downloader_alias_scope_without_expanding_url_arguments() {
    let helpers = ["ci_download_to".to_string()];
    for name in [
        "literal-assignment-command",
        "prefixed-command",
        "configured-helper-command",
    ] {
        let script = argv_script(name);
        let before = assign::probe::count();
        let binding_reads = assign::probe::binding_scans();
        let low = test_adapters::download_hits_low(&script, &helpers);
        assert_eq!(assign::probe::count(), before, "{name}");
        assert_eq!(assign::probe::binding_scans(), binding_reads + 1, "{name}");
        assert_eq!(low.len(), 1, "{name}");
        assert!(low[0].unanalyzable && low[0].indirect_command, "{name}");
        let max = test_adapters::download_hits(&script, &helpers);
        assert_eq!(max.len(), 1, "{name}");
        assert!(!max[0].unanalyzable, "{name}");
    }
    assert!(
        test_adapters::download_hits_low(&argv_script("non-downloader-command"), &helpers)
            .is_empty()
    );
}

#[test]
fn low_does_not_claim_unsafe_urls_when_dynamic_arguments_can_change_url_slots() {
    for name in [
        "dynamic-output-flags",
        "static-host-dynamic-path",
        "mixed-literal-and-dynamic-url-command",
    ] {
        let low = test_adapters::download_hits_low(&argv_script(name), &[]);
        assert_eq!(low.len(), 1, "{name}");
        assert!(low.iter().all(|hit| hit.unanalyzable), "{name}");
    }
    // At max this argument becomes --output, making the URL an output filename.
    assert!(test_adapters::download_hits(&argv_script("dynamic-output-flags"), &[]).is_empty());
}

#[test]
fn low_keeps_non_url_option_operands_out_of_url_diagnostics() {
    for name in [
        "dynamic-output-operand",
        "dynamic-header-operand",
        "dynamic-inline-option-operands",
        "dynamic-attached-short-operands",
        "dynamic-cluster-option-operand",
        "dynamic-option-looking-header-operand",
        "dynamic-wget-output-operand",
    ] {
        let script = argv_script(name);
        let low = judge::filter_trusted(test_adapters::download_hits_low(&script, &[]), &hosts());
        assert!(low.is_empty(), "{name}");
    }
}

#[test]
fn non_ascii_non_url_operands_do_not_panic_during_prefix_classification() {
    let script = argv_script("unicode-non-url-operand");
    assert!(test_adapters::download_hits(&script, &[]).is_empty());
    assert!(test_adapters::download_hits_low(&script, &[]).is_empty());
}

#[test]
fn low_retains_downloader_scope_after_an_unquoted_empty_wrapper() {
    let script = argv_script("elided-wrapper-command");
    let max = test_adapters::download_hits(&script, &[]);
    assert_eq!(max.len(), 1);
    let before = assign::probe::count();
    let low = test_adapters::download_hits_low(&script, &[]);
    assert_eq!(assign::probe::count(), before);
    assert_eq!(low.len(), 1);
    assert!(low[0].unanalyzable && low[0].indirect_command);
}

#[test]
fn command_aliases_do_not_supply_shell_separators_or_redirections() {
    for name in ["literal-command-separators", "heredoc-command-prefix"] {
        let script = argv_script(name);
        assert!(
            test_adapters::download_hits(&script, &[]).is_empty(),
            "{name}"
        );
        assert!(
            test_adapters::download_hits_low(&script, &[]).is_empty(),
            "{name}"
        );
    }
}

#[test]
fn dynamic_option_names_use_the_selected_uncertainty_policy() {
    let workflow = ".github/workflows/dynamic-option-name.yml";
    let source = std::fs::read_to_string(fixture_root("effort-argv").join(workflow)).unwrap();
    // Max expands --$FLAG to --output, making the following token a filename.
    assert!(test_adapters::check_source(workflow, &source, &hosts(), &[]).is_empty());
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let result = check_source_low(workflow, &source, &hosts(), &[], policy);
        assert_eq!(
            result.findings.len(),
            usize::from(policy == Unanalyzable::Report)
        );
        assert_eq!(
            result.advisories.len(),
            usize::from(policy == Unanalyzable::Advise)
        );
        for finding in result.findings.iter().chain(&result.advisories) {
            assert!(finding.message.contains("unanalyzable at effort low"));
            assert!(finding.message.contains("--$FLAG"));
            assert!(finding.message.contains("literal option names"));
            assert!(!finding.message.contains("does not verify"));
        }
    }
}
const COVERAGE_WORKFLOW: &str = ".github/workflows/coverage.yml";

fn fixture_source() -> String {
    std::fs::read_to_string(fixture_root("effort-argv").join(COVERAGE_WORKFLOW)).unwrap()
}

fn script(name: &str) -> String {
    let workflow: serde_yaml::Value = serde_yaml::from_str(&fixture_source()).unwrap();
    workflow["jobs"]["verify"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|step| step["name"].as_str() == Some(name))
        .unwrap()["run"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn alias_identity_proofs_do_not_broaden_download_target_scope() {
    for name in [
        "downloader-alias-without-http-url",
        "unrelated-literal-binding",
        "separator-only-command-prefix",
        "multiple-non-downloader-commands",
    ] {
        let script = script(name);
        assert!(
            test_adapters::download_hits(&script, &[]).is_empty(),
            "max: {name}"
        );
        assert!(
            test_adapters::download_hits_low(&script, &[]).is_empty(),
            "low: {name}"
        );
    }
}

#[test]
fn literal_url_positions_survive_option_end_markers_and_ordinary_short_flags() {
    for name in ["explicit-end-of-options", "ordinary-short-option-cluster"] {
        let script = script(name);
        let max = test_adapters::download_hits(&script, &[]);
        let low = test_adapters::download_hits_low(&script, &[]);
        assert_eq!(max.len(), 1, "{name}");
        assert_eq!(low.len(), 1, "{name}");
        assert!(!low[0].unanalyzable, "{name}");
        assert_eq!(low[0].url, max[0].url, "{name}");
        assert!(judge::filter_trusted(low, &hosts()).is_empty(), "{name}");
    }
}

#[test]
fn dynamic_short_option_names_route_uncertainty_through_each_policy() {
    let script = script("dynamic-short-option-name");
    // Max proves that -$FLAG becomes -o and consumes the following filename.
    assert!(test_adapters::download_hits(&script, &[]).is_empty());
    let low = test_adapters::download_hits_low(&script, &[]);
    assert_eq!(low.len(), 1);
    assert!(low[0].unanalyzable);
    assert_eq!(low[0].url, "-$FLAG");

    let source = fixture_source();
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let result = check_source_low(COVERAGE_WORKFLOW, &source, &hosts(), &[], policy);
        assert_eq!(
            result.findings.len(),
            usize::from(policy == Unanalyzable::Report)
        );
        assert_eq!(
            result.advisories.len(),
            usize::from(policy == Unanalyzable::Advise)
        );
        for finding in result.findings.iter().chain(&result.advisories) {
            assert!(finding.message.contains("-$FLAG"));
            assert!(finding.message.contains("unanalyzable at effort low"));
            assert!(finding.message.contains("literal option names"));
        }
    }
}
const OPERANDS: &str = ".github/workflows/dynamic-option-operands.yml";

fn operand_source() -> String {
    std::fs::read_to_string(fixture_root("effort-argv").join(OPERANDS)).unwrap()
}

fn operand_script(name: &str) -> String {
    let workflow: serde_yaml::Value = serde_yaml::from_str(&operand_source()).unwrap();
    workflow["jobs"]["verify"]["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|step| step["name"].as_str() == Some(name))
        .unwrap()["run"]
        .as_str()
        .unwrap()
        .to_string()
}

#[test]
fn only_quoted_option_values_preserve_the_following_url_slot() {
    for (unquoted, quoted) in [
        ("unquoted-output-operand", "quoted-output-operand"),
        ("unquoted-attached-output", "quoted-attached-output"),
        ("unquoted-inline-output", "quoted-inline-output"),
    ] {
        let script = operand_script(unquoted);
        assert!(
            test_adapters::download_hits(&script, &[]).is_empty(),
            "{unquoted}"
        );
        let low = test_adapters::download_hits_low(&script, &[]);
        assert_eq!(low.len(), 1, "{unquoted}");
        assert!(low[0].unanalyzable, "{unquoted}");

        let script = operand_script(quoted);
        let max = test_adapters::download_hits(&script, &[]);
        let low = test_adapters::download_hits_low(&script, &[]);
        assert_eq!(max.len(), 1, "{quoted}");
        assert_eq!(low.len(), 1, "{quoted}");
        assert!(!low[0].unanalyzable, "{quoted}");
        assert_eq!(low[0].url, max[0].url, "{quoted}");
    }
}

#[test]
fn uncertain_option_values_follow_policy_without_dropping_literal_violations() {
    let source = operand_source();
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let result = check_source_low(OPERANDS, &source, &hosts(), &[], policy);
        assert_eq!(
            result.findings.len(),
            if policy == Unanalyzable::Report { 6 } else { 3 }
        );
        assert_eq!(
            result.advisories.len(),
            if policy == Unanalyzable::Advise { 3 } else { 0 }
        );
        let shapes: Vec<_> = result
            .findings
            .iter()
            .chain(&result.advisories)
            .filter(|finding| finding.message.contains("unanalyzable at effort low"))
            .collect();
        assert_eq!(
            shapes.len(),
            if policy == Unanalyzable::Ignore { 0 } else { 3 }
        );
        for shape in shapes {
            assert!(shape.message.contains("$OUT"));
            assert!(!shape.message.contains("does not verify"));
        }
    }
}

#[test]
fn escaped_option_values_do_not_split_but_doubled_backslashes_allow_expansion() {
    let path = ".github/workflows/escaped-option-values.yml";
    let source = std::fs::read_to_string(fixture_root("effort-argv").join(path)).unwrap();
    assert!(test_adapters::check_source(path, &source, &hosts(), &[]).is_empty());
    for policy in [
        Unanalyzable::Report,
        Unanalyzable::Advise,
        Unanalyzable::Ignore,
    ] {
        let result = check_source_low(path, &source, &hosts(), &[], policy);
        assert_eq!(
            result.findings.len(),
            usize::from(policy == Unanalyzable::Report)
        );
        assert_eq!(
            result.advisories.len(),
            usize::from(policy == Unanalyzable::Advise)
        );
        for row in result.findings.iter().chain(&result.advisories) {
            assert!(row.message.contains("step 4"), "{row:?}");
            assert!(row.message.contains("unanalyzable at effort low"));
        }
    }
}
