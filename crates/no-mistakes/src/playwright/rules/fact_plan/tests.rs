use super::{fact_plan_for_consumers, PlaywrightFactConsumers};
use std::path::Path;

#[test]
fn flow_only_fallback_plan_uses_the_configured_test_inventory() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/check-runner/playwright-test-flow/fixture");
    let root = root.canonicalize().unwrap();
    let config = serde_yaml::from_str(include_str!(
        "../../../../../../test-cases/check-runner/playwright-test-flow/fixture/.no-mistakes.yml"
    ))
    .unwrap();
    let plan = fact_plan_for_consumers(
        &root,
        None,
        &config,
        PlaywrightFactConsumers::default(),
        None,
    )
    .unwrap()
    .unwrap();
    assert!(plan.flow_tests().contains(&root.join("e2e/flow.spec.ts")));
    assert!(!plan
        .flow_tests()
        .contains(&root.join("other/outside.spec.ts")));
    assert_eq!(plan.paths().count(), 0);
    assert!(plan.file(&root.join("other/outside.spec.ts")).is_none());
}
