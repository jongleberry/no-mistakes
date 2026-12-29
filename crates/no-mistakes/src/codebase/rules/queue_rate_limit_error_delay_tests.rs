use super::RULE_ID;
use crate::codebase::ts_source::facts::{collect_ts_facts, TsFactPlan};
use crate::codebase::ts_source::module_facts::arguments::{
    InstancePropertyEvidence, InstancePropertyValue, PathProvenance,
};
use std::path::PathBuf;
use std::sync::Arc;

fn provenance_for(rel: &str) -> (PathBuf, Arc<PathProvenance>) {
    assert_eq!(RULE_ID, "queue-rate-limit-error-delay");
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
fn absent_arg_and_instance_edge_case_provenance_are_collected() {
    let (_, prov) = provenance_for("absent-edge-cases.ts");
    let entries: Vec<&Vec<(usize, Option<String>)>> =
        prov.absent_or_non_finite_args.values().collect();
    assert_eq!(entries.len(), 3, "{entries:?}");
    assert!(entries
        .iter()
        .any(|s| s.contains(&(0, Some("retryAfterMs".to_string())))));

    let (_, inst) = provenance_for("instance-edge-cases.ts");
    assert_eq!(inst.call_derived_constructs.len(), 1);
    assert!(inst
        .instance_properties
        .values()
        .any(|ev| ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)));
    assert!(inst
        .instance_properties
        .values()
        .any(|ev| ev.opaque_mutation));
}

#[test]
fn instance_review_tracks_throws_opaque_writes_and_assign_bindings() {
    let (path, prov) = provenance_for("instance-review.ts");
    let evidence: Vec<&InstancePropertyEvidence> = prov.instance_properties.values().collect();
    assert!(evidence
        .iter()
        .any(|ev| ev.properties.get("delayMs") == Some(&InstancePropertyValue::Invalid)));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0
        && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)
        && !ev.positive_through_throws.contains("delayMs")));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0
        && !ev.opaque_mutation
        && ev.positive_through_throws.contains("delayMs")));
    assert!(evidence
        .iter()
        .any(|ev| ev.opaque_mutation && !ev.properties.contains_key("delayMs")));
    assert!(evidence.iter().any(|ev| ev.opaque_mutation
        && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)));
    assert!(evidence.iter().any(|ev| ev.throw_count > 0
        && ev.opaque_mutation
        && ev.properties.get("delayMs") == Some(&InstancePropertyValue::Positive)
        && !ev.positive_through_throws.contains("delayMs")));
    let source = std::fs::read_to_string(&path).unwrap();
    let nested_new = source
        .find("Object.assign(new Error(), { delayMs: 1000 })")
        .and_then(|at| source[at..].find("new Error()").map(|inner| at + inner))
        .expect("nested assign");
    let nested = prov.instance_properties.get(&(nested_new as u32));
    assert_eq!(
        nested.and_then(|ev| ev.properties.get("delayMs")),
        Some(&InstancePropertyValue::Invalid)
    );
}
