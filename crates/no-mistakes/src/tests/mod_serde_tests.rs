use super::*;

#[test]
fn impact_reason_resource_details_round_trip_and_legacy_details_are_optional() {
    let reason = ImpactReason::new(
        "resources/schema.sql".to_string(),
        vec![
            "resources/schema.sql".to_string(),
            "src/load.ts".to_string(),
            "src/load.test.ts".to_string(),
        ],
        vec!["resource".to_string(), "dependency".to_string()],
        vec![
            Some(ImpactEdgeDetail::Resource {
                consumer_file: "src/load.ts".to_string(),
                call_sites: vec![ResourceCallSite {
                    call_kind: "read-file".to_string(),
                    line: 8,
                }],
            }),
            None,
        ],
    );
    let json = serde_json::to_string(&reason).unwrap();
    assert!(json.contains("via_details"));
    assert_eq!(serde_json::from_str::<ImpactReason>(&json).unwrap(), reason);

    let legacy = r#"{"changed_file":"a.ts","path":["a.ts","a.test.ts"],"via":["dependency"]}"#;
    let legacy_reason: ImpactReason = serde_json::from_str(legacy).unwrap();
    assert!(legacy_reason.via_details.is_empty());
    assert!(!serde_json::to_string(&legacy_reason)
        .unwrap()
        .contains("via_details"));
}

#[test]
fn confidence_display_and_resource_call_site_ordering_are_stable() {
    assert_eq!(Confidence::Low.display_emoji(), "🔴 Low");
    assert_eq!(Confidence::Medium.display_emoji(), "🟡 Medium");
    assert_eq!(Confidence::High.display_emoji(), "🟢 High");

    let first = ResourceCallSite {
        call_kind: "read-file".to_string(),
        line: 4,
    };
    let second = ResourceCallSite {
        call_kind: "read-file".to_string(),
        line: 8,
    };
    assert_eq!(first.partial_cmp(&second), Some(std::cmp::Ordering::Less));
    assert!(first < second);
}

#[test]
fn package_paths_share_edge_evidence_until_a_setup_extension() {
    use no_mistakes::codebase::dependencies::graph::EdgeKind;
    let mut pool = plan_types::PackageReasons::default();
    let node = no_mistakes::codebase::dependencies::graph::NodeId::module("a");
    let a = pool.name(&node, std::path::Path::new("."));
    let again = pool.name(&node, std::path::Path::new("."));
    assert!(std::ptr::eq(&*a, &*again));
    let first = pool.reason(
        "package.json",
        vec![a, "b".to_owned().into()],
        vec![EdgeKind::Import],
    );
    let other = pool.reason(
        "other/package.json",
        vec!["c".to_owned().into(), "d".to_owned().into()],
        vec![EdgeKind::Import],
    );
    assert!(std::ptr::eq(&first.via, &other.via));
    assert!(std::ptr::eq(&first.via_details, &other.via_details));
    let mut extended = first.clone();
    extended.append_hop("spec.ts".into(), "playwright-setup".into());
    assert_eq!(extended.path, ["a", "b", "spec.ts"]);
    assert_eq!(extended.via_details, [None, None]);
    assert_eq!(first.path, ["a", "b"]);
    assert_eq!(other.via, ["dependency"]);
    assert_eq!(first.via_details, [None]);
}
