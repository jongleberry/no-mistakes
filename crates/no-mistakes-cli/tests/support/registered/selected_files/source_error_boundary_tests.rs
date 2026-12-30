use super::*;
use crate::codebase::rules;

use crate::test_support::entrypoints::CHECKS;
#[test]
fn source_entrypoints_reject_malformed_options_and_invalid_include_globs() {
    let mut failures = Vec::new();
    for &(rule, check) in CHECKS {
        let root = crate::codebase::ts_resolver::normalize_path(
            &crate::test_support::rule_fixture_root(rule).join("fail"),
        );
        let original =
            crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        let files = discover_files(&root, &original.filesystem.skip_directories);
        assert!(!files.is_empty(), "{rule}");
        for malformed_options in [true, false] {
            let mut config = original.clone();
            let selected = config
                .rules
                .iter_mut()
                .find(|item| item.rule == rule)
                .unwrap();
            let expected = if malformed_options {
                selected.options =
                    no_mistakes_rule_kernel::config::rules::RuleOptions::new(false).unwrap();
                rule
            } else {
                selected.include = vec!["[".into()];
                "glob"
            };
            match check(&root, &config, &files) {
                Err(error) if format!("{error:#}").contains(expected) => {}
                Err(error) => failures.push(format!(
                    "{rule}: wrong diagnostic for malformed-options={malformed_options}: {error:#}"
                )),
                Ok(findings) => failures.push(format!(
                    "{rule}: accepted malformed-options={malformed_options}; returned {} findings",
                    findings.len()
                )),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn sourced_actions_prepared_entrypoints_defer_suppression() {
    for rule in [
        "github-actions-checkout-credentials",
        "github-actions-job-permissions",
    ] {
        let root = crate::codebase::ts_resolver::normalize_path(
            &crate::test_support::rule_fixture_root(rule).join("suppression"),
        );
        let config =
            crate::config::v2::load_v2_config(&root, Some(&root.join(".no-mistakes.yml"))).unwrap();
        let files = discover_files(&root, &config.filesystem.skip_directories);
        let sources = rules::source_store_for_files(&files);
        let (suppressed, mut raw) = if rule == "github-actions-checkout-credentials" {
            (
                rules::github_actions_checkout_credentials::check(&root, &config).unwrap(),
                crate::test_support::registered::checkout(&root, &config, &files, &sources)
                    .unwrap(),
            )
        } else {
            (
                rules::github_actions_job_permissions::check(&root, &config).unwrap(),
                crate::test_support::registered::permissions(&root, &config, &files, &sources)
                    .unwrap(),
            )
        };
        assert!(raw.len() > suppressed.len(), "{rule}: raw={raw:?}");
        crate::test_support::registered::suppress(&root, &mut raw, &sources);
        assert_eq!(raw, suppressed, "{rule}");
    }
}
