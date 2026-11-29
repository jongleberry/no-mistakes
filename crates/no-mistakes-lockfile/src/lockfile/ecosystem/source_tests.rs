use super::super::{diff, packages_for_diff, PackageManager, ResolutionKind, ResolvedPackage};
use crate::test_support::fixture_text;

fn fixture(dir: &str, name: &str) -> String {
    fixture_text(format!("test-cases/lockfile/{dir}/{name}"))
}

fn expect(
    packages: &[ResolvedPackage],
    name: &str,
    version: &str,
    fingerprint: &str,
    kind: ResolutionKind,
) {
    let package = packages
        .iter()
        .find(|package| package.name == name)
        .unwrap_or_else(|| panic!("missing {name}"));
    assert_eq!(package.version, version, "{name}");
    assert_eq!(package.fingerprint, fingerprint, "{name}");
    assert_eq!(package.kind, kind, "{name}");
}

include!("source_json_tests.rs");
include!("source_toml_tests.rs");
include!("source_text_tests.rs");
include!("source_legacy_tests.rs");
include!("source_identity_tests.rs");
include!("source_spelling_tests.rs");
