// no-mistakes-disable-file test-correspondence: unit tests for prepared_plan fixture reachability under src/tests/
use super::{framework_args, PreparedTestPlanRequest, TestFramework};
use std::path::PathBuf;

#[test]
fn unknown_package_keeps_unrelated_fixture_edges() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/test-plan/rust-fixture-importers")
        .canonicalize()
        .unwrap();
    let mut args = framework_args(&root, TestFramework::Cargo);
    args.framework = None;
    args.changed_file = vec![root.join("consumer.js")];
    let mut request = PreparedTestPlanRequest::prepare(&args).unwrap();
    request
        .lockfile_changed_packages
        .push(super::LockfileChangedPackage {
            package_name: "unknown-distribution".into(),
            lockfile_rel: "uv.lock".into(),
            manifest_scope: Vec::new(),
            resolution_change: super::ResolutionChange::None,
            warn_if_untraceable: true,
        });
    let sample = super::NodeId::file(root.join("assets/test-cases/python/sample.py"));
    let reader = super::NodeId::file(root.join("tests/python.rs"));
    assert!(request
        .graph()
        .unwrap()
        .dependents_of_node(&sample)
        .into_iter()
        .flatten()
        .any(|(node, _)| node == &reader));
}
