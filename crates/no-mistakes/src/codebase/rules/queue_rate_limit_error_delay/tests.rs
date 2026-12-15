use super::judge::call_arguments;
use super::options::{collect_application_errors, DelaySpec, Target};
use super::{check_with_catalog, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan, TsFileFacts};
use crate::codebase::ts_source::module_facts::arguments::InstancePropertyValue;
use crate::config::v2::schema::NoMistakesConfig;
use std::path::{Path, PathBuf};

mod candidate_targets;
mod mixed_resolution;

fn instance_target(prop: &str) -> Target {
    Target {
        module: "glide-mq".to_string(),
        export: "Worker.RateLimitError".to_string(),
        delay: DelaySpec::InstanceProperty(prop.to_string()),
    }
}

fn config_messages(config: &NoMistakesConfig) -> Vec<String> {
    let mut errors = Vec::new();
    for rule in config
        .rules
        .iter()
        .filter(|rule| rule.enabled && rule.rule == RULE_ID)
    {
        if let Err(error) = config.effective_rule_analysis(rule) {
            errors.push(error.to_string());
        }
        match collect_application_errors(Path::new("/repo"), config, rule) {
            Ok(found) => errors.extend(found),
            Err(error) => errors.push(format!("{error:#}")),
        }
    }
    errors
}

#[test]
fn collect_config_errors_reports_unknown_fields_and_invalid_analysis_policy() {
    let bad_yaml = r#"
version: 2
rules:
  - rule: queue-rate-limit-error-delay
    scope: repository
    options:
      unanalyzable: bogus
      unknownField: true
      targets: []
"#;
    let config: NoMistakesConfig = serde_yaml::from_str(bad_yaml).unwrap();
    assert!(!config_messages(&config).is_empty());

    let valid_yaml = r#"
version: 2
rules:
  - rule: queue-rate-limit-error-delay
    scope: repository
    options:
      targets:
        - module: glide-mq
          export: Worker.RateLimitError
          instanceDelayProperty: delayMs
"#;
    let valid_config: NoMistakesConfig = serde_yaml::from_str(valid_yaml).unwrap();
    let ok_errors = config_messages(&valid_config);
    assert!(ok_errors.is_empty(), "{ok_errors:?}");
}

#[test]
fn call_arguments_and_entry_guards_handle_edge_cases() {
    let broken = TsFileFacts {
        parse_error: Some("syntax error".to_string()),
        ..TsFileFacts::default()
    };
    let broken_args = call_arguments(&broken, 0);
    assert!(broken_args.values.is_none() && broken_args.absent.is_none());

    let empty_facts = TsFileFacts::default();
    let empty_args = call_arguments(&empty_facts, 0);
    assert!(empty_args.values.is_none() && empty_args.absent.is_none());

    let empty_cfg = NoMistakesConfig::default();
    let empty_res = check_with_catalog(
        Path::new("/repo"),
        &empty_cfg,
        None,
        &CheckFactMap::default(),
        None,
    )
    .unwrap();
    assert!(empty_res.findings.is_empty());

    let active_cfg: NoMistakesConfig = serde_yaml::from_str(
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
    )
    .unwrap();
    assert!(check_with_catalog(
        Path::new("/repo"),
        &active_cfg,
        None,
        &CheckFactMap::default(),
        None,
    )
    .is_err());
}

#[test]
fn absent_arg_projection_handles_signed_non_finite_const_objects_and_guards() {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-rate-limit-error-delay/absent-edge-cases.ts");
    let map = collect_ts_facts(
        std::slice::from_ref(&fixture),
        TsFactPlan {
            module_bindings: true,
            call_arguments: true,
            ..TsFactPlan::default()
        },
    );
    let facts = map.get(&fixture).expect("parsed fixture facts");
    let provenance = facts
        .module_bindings
        .as_deref()
        .and_then(|m| m.path_provenance.as_deref())
        .expect("path provenance");
    let entries: Vec<&Vec<(usize, Option<String>)>> =
        provenance.absent_or_non_finite_args.values().collect();
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert!(entries
        .iter()
        .any(|slots| slots.contains(&(0, Some("retryAfterMs".to_string())))));
}
