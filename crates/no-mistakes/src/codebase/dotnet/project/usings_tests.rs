use super::*;

#[test]
fn evaluated_usings_and_import_flags_match_msbuild_semantics() {
    let payload = serde_json::json!({
        "Properties": {
            "ImportDirectoryBuildProps": "true",
            "ImportDirectoryBuildTargets": ""
        },
        "Items": {
            "Using": [
                { "Identity": "Core.Alpha" },
                { "identity": " Core.Beta " },
                { "Identity": "   " }
            ]
        }
    });
    let usings = evaluated_usings(payload.get("Items"));
    assert_eq!(
        usings,
        BTreeSet::from(["Core.Alpha".to_string(), "Core.Beta".to_string()])
    );

    let mut facts = super::super::DotnetProjectFacts::default();
    apply_import_flags(payload.get("Properties"), &mut facts);
    assert!(facts.import_directory_build_props);
    assert!(!facts.import_directory_build_targets);

    let disabled = serde_json::json!({
        "ImportDirectoryBuildProps": "false",
        "ImportDirectoryBuildTargets": "TRUE"
    });
    apply_import_flags(Some(&disabled), &mut facts);
    assert!(!facts.import_directory_build_props);
    assert!(facts.import_directory_build_targets);
}
