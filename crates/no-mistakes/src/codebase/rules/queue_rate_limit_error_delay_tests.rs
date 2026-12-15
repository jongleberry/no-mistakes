use super::{check_with_catalog, collect_application_errors, RULE_ID};
use crate::codebase::check_facts::CheckFactMap;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use crate::codebase::ts_source::module_facts::arguments::{
    InstancePropertyEvidence, InstancePropertyValue, PathProvenance,
};
use crate::config::v2::schema::NoMistakesConfig;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn config_messages(config: &NoMistakesConfig) -> Vec<String> {
    let mut errors = Vec::new();
    for rule in config.rules.iter().filter(|r| r.enabled && r.rule == RULE_ID) {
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

fn provenance_for(rel: &str) -> (PathBuf, Arc<PathProvenance>) {
    let fixture = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-rate-limit-error-delay")
        .join(rel);
    let plan = TsFactPlan {
        module_bindings: true,
        call_arguments: true,
        ..TsFactPlan::default()
    };
    let map = collect_ts_facts(std::slice::from_ref(&fixture), plan);
    let prov = map
        .get(&fixture)
        .and_then(|f| f.module_bindings.as_deref())
        .and_then(|m| m.path_provenance.as_ref())
        .expect("path provenance")
        .clone();
    (fixture, prov)
}

#[test]
fn collect_config_errors_reports_unknown_fields_and_invalid_analysis_policy() {
    let bad_yaml = "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unanalyzable: bogus\n      unknownField: true\n      targets: []\n";
    let config: NoMistakesConfig = serde_yaml::from_str(bad_yaml).unwrap();
    assert!(!config_messages(&config).is_empty());

    let valid_yaml = "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n";
    let valid_config: NoMistakesConfig = serde_yaml::from_str(valid_yaml).unwrap();
    let ok_errors = config_messages(&valid_config);
    assert!(ok_errors.is_empty(), "{ok_errors:?}");
}

#[test]
fn check_with_catalog_entry_guards_and_broken_parse_are_covered() {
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

    for yaml in [
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unanalyzable: bogus\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      unknownField: 1\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets: []\n",
        "version: 2\nrules:\n  - rule: queue-rate-limit-error-delay\n    scope: repository\n    options:\n      targets:\n        - module: glide-mq\n          export: Worker.RateLimitError\n          instanceDelayProperty: delayMs\n",
    ] {
        let cfg: NoMistakesConfig = serde_yaml::from_str(yaml).unwrap();
        assert!(check_with_catalog(Path::new("/repo"), &cfg, None, &CheckFactMap::default(), None).is_err());
    }

    let broken_root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/queue-rate-limit-error-delay/broken-parse");
    let findings = crate::codebase::rules::run_check(&broken_root, None, None).unwrap();
    assert_eq!(findings.len(), 1, "{findings:?}");
    assert_eq!(findings[0].file, "broken.ts");
    assert_eq!(findings[0].target.as_deref(), Some("unanalyzable"));
}

#[test]
fn absent_arg_and_instance_edge_case_provenance_are_collected() {
    let (_, prov) = provenance_for("absent-edge-cases.ts");
    let entries: Vec<&Vec<(usize, Option<String>)>> = prov.absent_or_non_finite_args.values().collect();
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert!(entries.iter().any(|s| s.contains(&(0, Some("retryAfterMs".to_string())))));

    let (_, inst) = provenance_for("instance-edge-cases.ts");
    assert_eq!(inst.call_derived_constructs.len(), 1);
    assert!(inst.instance_properties.values().any(|ev| ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)));
    assert!(inst.instance_properties.values().any(|ev| ev.opaque_mutation));
}

#[test]
fn instance_review_tracks_throws_opaque_writes_and_assign_bindings() {
    let (path, prov) = provenance_for("instance-review.ts");
    let evidence: Vec<&InstancePropertyEvidence> = prov.instance_properties.values().collect();
    assert!(evidence.iter().any(|ev| ev.properties.get("delayMs") == Some(&InstancePropertyValue::Invalid)));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0 && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive) && !ev.positive_through_throws.contains("delayMs")));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0 && !ev.opaque_mutation && ev.positive_through_throws.contains("delayMs")));
    assert!(evidence.iter().any(|ev| ev.opaque_mutation && !ev.properties.contains_key("delayMs")));
    assert!(evidence.iter().any(|ev| ev.opaque_mutation && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0 && ev.opaque_mutation && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive) && !ev.positive_through_throws.contains("delayMs")));
    let source = std::fs::read_to_string(&path).unwrap();
    let nested_new = source
        .find("Object.assign(new Error(), { delayMs: 1000 })")
        .and_then(|at| source[at..].find("new Error()").map(|inner| at + inner))
        .expect("nested assign");
    let nested = prov.instance_properties.get(&(nested_new as u32));
    assert_eq!(nested.and_then(|ev| ev.properties.get("delayMs")), Some(&InstancePropertyValue::Invalid));
}
