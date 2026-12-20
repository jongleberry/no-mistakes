use super::*;
use crate::test_support::fixture_text;

const SAMPLE: &str = r#"{
  "lockfileVersion": 0,
  "packages": {
    "lodash": ["lodash@4.17.21", {}, {
      "integrity": "sha512-abc123",
      "resolved": "https://registry.npmjs.org/lodash/-/lodash-4.17.21.tgz"
    }],
    "@scope/pkg": ["@scope/pkg@2.0.0", {}, {
      "integrity": "sha512-scoped"
    }],
    "no-info": ["no-info@1.0.0", {}]
  }
}"#;

#[test]
fn parse_basic() {
    let pkgs = parse(SAMPLE);
    let lodash = pkgs.iter().find(|p| p.name == "lodash").unwrap();
    assert_eq!(lodash.version, "4.17.21");
    assert_eq!(lodash.fingerprint, "sha512-abc123");
    assert_eq!(lodash.kind, ResolutionKind::Registry);
}

#[test]
fn parse_scoped() {
    let pkgs = parse(SAMPLE);
    let scoped = pkgs.iter().find(|p| p.name == "@scope/pkg").unwrap();
    assert_eq!(scoped.version, "2.0.0");
    assert_eq!(scoped.fingerprint, "sha512-scoped");
}

#[test]
fn parse_no_info() {
    let pkgs = parse(SAMPLE);
    let ni = pkgs.iter().find(|p| p.name == "no-info").unwrap();
    assert_eq!(ni.fingerprint, "");
}

#[test]
fn parse_invalid_json() {
    assert!(parse("{ invalid").is_empty());
}

#[test]
fn parse_no_packages() {
    assert!(parse("{}").is_empty());
}

#[test]
fn parse_non_array_entry_skipped() {
    let content = r#"{"packages": {"pkg": "not-an-array"}}"#;
    let pkgs = parse(content);
    assert!(pkgs.is_empty());
}

#[test]
fn parse_uses_resolved_when_no_integrity() {
    let content = r#"{
      "packages": {
        "pkg": ["pkg@1.0.0", {}, {
          "resolved": "https://example.com/pkg.tgz"
        }]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs[0].fingerprint, "https://example.com/pkg.tgz");
}

#[test]
fn parse_empty_specifier_version() {
    let content = r#"{"packages": {"pkg": ["pkg", {}, {"integrity": "sha512-x"}]}}"#;
    let pkgs = parse(content);
    assert_eq!(pkgs[0].version, "");
}

#[test]
fn parse_bun_jsonc_with_comments_after_trailing_commas() {
    let content = fixture_text("fixtures/lockfile/bun-jsonc/comments/bun.lock");
    let packages = parse_checked(&content).expect("valid Bun JSONC");
    assert_eq!(parse(&content), packages);
    assert_eq!(packages.len(), 1);
    assert_eq!(packages[0].name, "pkg");
    assert_eq!(packages[0].version, "1.0.0");
    assert_eq!(
        packages[0].fingerprint,
        "https://packages.example/pkg?label=\"value\"/*inside*/"
    );
}

#[test]
fn parse_bun_jsonc_keeps_rejecting_malformed_documents() {
    for fixture in [
        "missing-comma",
        "loose-key",
        "unterminated-comment",
        "raw-newline",
        "unicode-whitespace",
    ] {
        let content = fixture_text(format!("fixtures/lockfile/bun-jsonc/{fixture}/bun.lock"));
        assert!(parse(&content).is_empty(), "{fixture}");
        assert_eq!(
            parse_checked(&content),
            Err(BunValidationError::Malformed),
            "{fixture}"
        );
    }
}

#[test]
fn parse_bun_jsonc_rejects_non_json_control_whitespace() {
    let template = fixture_text("fixtures/lockfile/bun-jsonc/control-whitespace/bun.lock");
    for whitespace in ["\u{000b}", "\u{000c}"] {
        let content = template.replace("__JSON_GAP__", whitespace);
        assert!(parse(&content).is_empty());
        assert_eq!(parse_checked(&content), Err(BunValidationError::Malformed));
    }
}

#[test]
fn parse_bun_jsonc_accepts_an_escaped_newline_in_a_string() {
    let content = fixture_text("fixtures/lockfile/bun-jsonc/escaped-newline/bun.lock");
    let packages = parse_checked(&content).expect("valid JSON escape");
    assert_eq!(packages[0].fingerprint, "first\nsecond");
}

#[test]
fn parse_bun_jsonc_accepts_json_tabs_and_comment_whitespace() {
    let content = fixture_text("fixtures/lockfile/bun-jsonc/tab-whitespace/bun.lock");
    let packages = parse_checked(&content).expect("valid Bun JSONC whitespace");
    assert_eq!(packages[0].name, "pkg");
}

#[test]
fn parse_preserves_slash_in_string() {
    let content = r#"{"packages": {"pkg": ["https://example.com/pkg@1.0.0", {}, {"integrity": "sha512-x"}]}}"#;
    let pkgs = parse(content);
    assert_eq!(pkgs[0].version, "1.0.0");
}

#[test]
fn parse_real_bun_lock_four_element_tuple() {
    // Real bun.lock format: ["spec", registry_url, peer_deps, {integrity, resolved}]
    // The integrity object is at index 3, not index 2.
    let content = r#"{
      "lockfileVersion": 0,
      "packages": {
        "is-fullwidth-code-point": [
          "is-fullwidth-code-point@3.0.0",
          "",
          {},
          { "integrity": "sha512-zqk+299z" }
        ]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs.len(), 1);
    assert_eq!(pkgs[0].name, "is-fullwidth-code-point");
    assert_eq!(pkgs[0].version, "3.0.0");
    assert_eq!(pkgs[0].fingerprint, "sha512-zqk+299z");
}

#[test]
fn parse_real_bun_lock_bare_sri_integrity() {
    // Real bun.lock stores integrity as a bare string at the last position, not in an object.
    let content = r#"{
      "lockfileVersion": 0,
      "packages": {
        "react": ["react@18.2.0", "https://registry.npmjs.org/react/-/react-18.2.0.tgz", {}, "sha512-real"]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs[0].fingerprint, "sha512-real");
}

#[test]
fn parse_nested_package_key_uses_specifier_name() {
    // Nested bun.lock keys like "@react-three/postprocessing/maath" contain a
    // slash beyond the scoped package boundary. The package name comes from the
    // specifier tuple element, not the key.
    let content = r#"{
      "lockfileVersion": 0,
      "packages": {
        "@react-three/postprocessing/maath": ["maath@0.6.0", {}, {"integrity": "sha512-x"}]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs.len(), 1);
    assert_eq!(pkgs[0].name, "maath");
    assert_eq!(pkgs[0].version, "0.6.0");
}

#[test]
fn parse_url_specifier_falls_back_to_key_name() {
    // When the specifier is a bare URL (no "pkg@" prefix) the derived name
    // would contain "://" — fall back to the map key in that case.
    let content = r#"{
      "lockfileVersion": 0,
      "packages": {
        "my-pkg": ["https://example.com/my-pkg.tgz", {}, {"integrity": "sha512-y"}]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs.len(), 1);
    assert_eq!(pkgs[0].name, "my-pkg");
}

#[test]
fn parse_four_element_no_integrity_falls_back_to_resolved() {
    let content = r#"{
      "lockfileVersion": 0,
      "packages": {
        "my-pkg": [
          "my-pkg@1.0.0",
          "",
          {},
          { "resolved": "https://example.com/my-pkg.tgz" }
        ]
      }
    }"#;
    let pkgs = parse(content);
    assert_eq!(pkgs[0].fingerprint, "https://example.com/my-pkg.tgz");
}

#[test]
fn parses_resolution_kinds_workspaces_and_validates_overrides() {
    let base_text = fixture_text("fixtures/lockfile/bun-resolution/kinds-base.lock");
    let head_text = fixture_text("fixtures/lockfile/bun-resolution/kinds-head.lock");
    let base = parse_checked(&base_text).unwrap();
    let head = parse_checked(&head_text).unwrap();
    let find = |name: &str| base.iter().find(|p| p.name == name).unwrap();
    assert_eq!(find("sample-reg").kind, ResolutionKind::Registry);
    assert_eq!(find("@sample/alpha").kind, ResolutionKind::Workspace);
    assert_eq!(find("@sample/alpha").version, "1.2.0");
    assert_eq!(find("@sample/leaf").kind, ResolutionKind::Workspace);
    assert_eq!(find("@sample/leaf").version, "0.4.0");
    assert_eq!(find("sample-root").kind, ResolutionKind::Workspace);
    assert_eq!(find("sample-dir").kind, ResolutionKind::Directory);
    assert_eq!(find("sample-tar").kind, ResolutionKind::Tarball);
    assert_eq!(find("sample-git").kind, ResolutionKind::Git);
    assert_eq!(find("sample-other").kind, ResolutionKind::Other);
    assert_eq!(base.iter().filter(|p| p.name == "@sample/alpha").count(), 1);
    assert_eq!(
        crate::lockfile::diff(&base, &head).changed,
        ["@sample/alpha", "@sample/leaf", "sample-git"]
    );

    for invalid in ["invalid-workspaces.lock", "invalid-overrides.lock"] {
        let content = fixture_text(format!("fixtures/lockfile/bun-resolution/{invalid}"));
        assert_eq!(
            parse_checked(&content),
            Err(BunValidationError::Malformed),
            "{invalid}"
        );
    }
}
