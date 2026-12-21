use super::rule_docs_helpers::{read, repo_root, rule_ids_from_source};

#[test]
fn dependency_license_policy_is_in_the_public_rule_inventory() {
    let rule = no_mistakes::codebase::rules::DEPENDENCY_LICENSE_POLICY;
    assert_eq!(rule, "dependency-license-policy");
    let root = repo_root();
    assert!(rule_ids_from_source(&root).contains(rule));
    let body = read(&crate::docs_rule_pages::reference_path(&root, rule));
    for phrase in [
        "inputPath",
        "inputFormat",
        "deniedLicenseIds",
        "deniedLicensePrefixes",
        "licenseAliases",
        "exceptions",
        "reason",
        "exactExceptionRequirements",
        "allowDeprecatedLicenseIds",
        "rejectCustomLicenseReferences",
        "reportStaleExceptions",
        "unanalyzable",
        "no-mistakes-disable-file",
        "no-mistakes-disable-line",
        "no-mistakes-disable-next-line",
    ] {
        assert!(body.contains(phrase), "missing {phrase}");
    }
    for path in [
        "docs/rules/README.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/cli/check.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/node-api.md",
        "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/rules.md",
        "docs/feature-parity.md",
    ] {
        assert!(read(&root.join(path)).contains(rule), "{path}");
    }
}
