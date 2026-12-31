use super::*;
use std::collections::BTreeSet;

fn classify_change(before: &str, after: &str) -> Result<PackageManifestChange, ()> {
    classify::classify_parsed(classify::parse(before, true), classify::parse(after, true))
}

fn fixture(name: &str) -> String {
    std::fs::read_to_string(
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/test-plan/package-manifest-diff")
            .join(name),
    )
    .unwrap()
}

#[test]
fn classifies_supported_dependency_maps_without_hiding_mixed_configuration() {
    let base = fixture("base.json");
    assert_eq!(
        classify_change(&base, &fixture("dependencies.json")),
        Ok(PackageManifestChange::DependencyOnly(BTreeSet::from([
            "alpha".to_string(),
            "dev".to_string(),
            "optional".to_string(),
            "peer".to_string(),
        ])))
    );
    let changed_names = BTreeSet::from([
        "alpha".to_string(),
        "dev".to_string(),
        "optional".to_string(),
        "peer".to_string(),
    ]);
    assert_eq!(
        classify_change(&base, &fixture("empty.json")),
        Ok(PackageManifestChange::DependencyOnly(changed_names.clone()))
    );
    assert_eq!(
        classify_change(&fixture("empty.json"), &base),
        Ok(PackageManifestChange::DependencyOnly(changed_names))
    );
    assert_eq!(
        classify_change(&base, &fixture("formatting.json")),
        Ok(PackageManifestChange::FormattingOnly)
    );
    assert_eq!(
        classify_change(&base, &fixture("mixed.json")),
        Ok(PackageManifestChange::Resolution {
            previous_name: Some("fixture".to_owned()),
            main_only: false,
        })
    );
    assert_eq!(
        classify_change(&base, &fixture("package-manager.json")),
        Ok(PackageManifestChange::Broad)
    );
    assert_eq!(
        classify_change(&base, &fixture("peer-meta.json")),
        Ok(PackageManifestChange::Broad)
    );
    assert_eq!(classify_change(&base, &fixture("malformed.json")), Err(()));
    assert_eq!(
        classify_change(&base, r#"{"name":"fixture","dependencies":"invalid"}"#),
        Err(())
    );
    assert_eq!(
        classify_change(r#"{"name":"fixture","dependencies":"invalid"}"#, &base),
        Err(())
    );
    assert_eq!(
        classify_change(&base, r#"{"name":"fixture","dependencies":{"alpha":1}}"#),
        Err(())
    );
    assert_eq!(
        classify_change(r#"{"name":"fixture","dependencies":{"alpha":1}}"#, &base),
        Err(())
    );
}
