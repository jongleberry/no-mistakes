use super::*;

#[test]
fn expand_unspecified_is_empty() {
    // Defensive arm: callers never pass Unspecified to expand().
    assert!(expand(&PermissionSpec::Unspecified).is_empty());
}

#[test]
fn read_all_and_write_all_respect_scope_capabilities_and_metadata() {
    let read_all = expand(&PermissionSpec::ReadAll);
    assert_eq!(read_all.get("contents"), Some(&PermissionLevel::Read));
    assert_eq!(read_all.get("metadata"), Some(&PermissionLevel::Read));
    assert!(!read_all.contains_key("id-token"));
    assert_eq!(read_all.get("models"), Some(&PermissionLevel::Read));

    let write_all = expand(&PermissionSpec::WriteAll);
    assert_eq!(write_all.get("contents"), Some(&PermissionLevel::Write));
    assert_eq!(write_all.get("id-token"), Some(&PermissionLevel::Write));
    assert_eq!(write_all.get("models"), Some(&PermissionLevel::Read));
    assert_eq!(
        write_all.get("vulnerability-alerts"),
        Some(&PermissionLevel::Read)
    );
    assert_eq!(write_all.get("metadata"), Some(&PermissionLevel::Read));
}

#[test]
fn empty_map_and_assumed_defaults_keep_metadata_and_baseline_scopes() {
    assert_eq!(
        expand(&PermissionSpec::Empty),
        BTreeMap::from([("metadata".to_string(), PermissionLevel::Read)])
    );
    let mapped = expand(&PermissionSpec::Map(BTreeMap::from([
        ("metadata".to_string(), PermissionLevel::None),
        ("issues".to_string(), PermissionLevel::Write),
    ])));
    assert_eq!(mapped.get("metadata"), Some(&PermissionLevel::None));
    assert_eq!(mapped.get("issues"), Some(&PermissionLevel::Write));

    assert_eq!(
        assumed_default_scopes(),
        BTreeMap::from([
            ("contents".to_string(), PermissionLevel::Read),
            ("metadata".to_string(), PermissionLevel::Read),
            ("packages".to_string(), PermissionLevel::Read),
        ])
    );
}
