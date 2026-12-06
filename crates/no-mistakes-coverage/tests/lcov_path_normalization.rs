//! Saved-fixture tests and snapshots for LCOV path normalization and security (#4800 Checklist §C).

mod common;

use common::{pretty_json, read_fixture_bytes};
use no_mistakes_coverage::{
    normalize_path, parse_lcov_bytes, NormalizeOptions, ParseDiagnosticKind, ParseOptions,
    PathNormalizeError,
};

#[test]
fn normalizes_posix_root_prefixes_relative_dots_and_file_urls() {
    let options = ParseOptions::with_normalize(
        NormalizeOptions::default()
            .with_root("/home/runner/work/repo/repo")
            .with_strip_prefix("/custom/strip/")
            .with_strip_ci_work_prefix(false),
    );
    let parsed = parse_lcov_bytes(
        &read_fixture_bytes("path_normalization_posix_root.lcov"),
        &options,
    );
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.report.files["web/lib/client.mts"].lines[&1], 6);
    assert_eq!(parsed.report.files["src/my file.ts"].lines[&1], 4);
    assert_eq!(parsed.report.files["src/localhost.ts"].lines[&1], 5);
    assert_eq!(parsed.report.files["src/triple_slash.ts"].lines[&1], 6);
    assert!(parsed
        .report
        .files
        .contains_key("/home/runner/work/repo/repo-other/src/sibling.ts"));
    insta::assert_snapshot!("path_normalization_posix_root", pretty_json(&parsed));
}

#[test]
fn normalizes_windows_drive_case_backslashes_file_urls_and_unc_paths() {
    let options = ParseOptions::with_normalize(
        NormalizeOptions::default()
            .with_root(r"C:\repo")
            .with_strip_prefix(r"\\fileserver\share\repo"),
    );
    let parsed = parse_lcov_bytes(
        &read_fixture_bytes("path_normalization_windows.lcov"),
        &options,
    );
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.report.files["backend/services/foo.mts"].lines[&1], 6);
    assert_eq!(
        parsed.report.files["backend/services/url_win.mts"].lines[&1],
        4
    );
    assert_eq!(parsed.report.files["backend/unc.mts"].lines[&1], 5);
    insta::assert_snapshot!("path_normalization_windows", pretty_json(&parsed));
}

#[test]
fn auto_strips_ci_work_prefixes_and_preserves_other_absolute_paths() {
    let parsed = parse_lcov_bytes(
        &read_fixture_bytes("path_normalization_ci_work.lcov"),
        &ParseOptions::default(),
    );
    assert!(parsed.diagnostics.is_empty());
    assert_eq!(parsed.report.files["src/api.mts"].lines[&1], 1);
    assert_eq!(parsed.report.files["src/index.mts"].lines[&1], 2);
    assert_eq!(parsed.report.files["src/win_api.mts"].lines[&1], 3);
    assert_eq!(parsed.report.files["src/gh_win.mts"].lines[&1], 5);
    assert_eq!(parsed.report.files["src/container.mts"].lines[&1], 8);
    assert_eq!(
        parsed.report.files["/work/repo-name/other/src/container.mts"].lines[&1],
        3
    );
    assert_eq!(
        parsed.report.files["/usr/local/lib/external.mts"].lines[&1],
        4
    );
    insta::assert_snapshot!("path_normalization_ci_work", pretty_json(&parsed));
}

#[test]
fn rejects_unsafe_and_outside_root_paths_scoped_to_their_record() {
    let options = ParseOptions::with_normalize(
        NormalizeOptions::default()
            .with_root("/repo")
            .with_strip_ci_work_prefix(false)
            .with_reject_outside_root(true),
    );
    let parsed = parse_lcov_bytes(&read_fixture_bytes("path_security.lcov"), &options);
    assert_eq!(parsed.report.len(), 1);
    assert_eq!(parsed.report.files["src/safe.ts"].lines[&10], 2);
    assert_eq!(parsed.diagnostics.len(), 10);
    assert!(parsed
        .diagnostics
        .iter()
        .all(|d| d.kind == ParseDiagnosticKind::InvalidPath));
    insta::assert_snapshot!("path_security", pretty_json(&parsed));

    let raw_nul = parse_lcov_bytes(
        b"SF:src/nul\0byte.ts\nDA:1,1\nend_of_record\nSF:/repo/src/after_nul.ts\nDA:2,3\nend_of_record\n",
        &options,
    );
    assert_eq!(raw_nul.diagnostics.len(), 1);
    assert_eq!(
        raw_nul.diagnostics[0].kind,
        ParseDiagnosticKind::InvalidPath
    );
    assert_eq!(raw_nul.report.files["src/after_nul.ts"].lines[&2], 3);
}

#[test]
fn covers_direct_path_normalization_variants_and_errors() {
    let posix_root = NormalizeOptions::default()
        .with_root("/")
        .with_reject_outside_root(true);
    assert_eq!(
        normalize_path("/src/root_child.ts", &posix_root),
        Ok("src/root_child.ts".to_string())
    );

    let win_drive_root = NormalizeOptions::default()
        .with_root(r"C:\")
        .with_reject_outside_root(true);
    assert_eq!(
        normalize_path(r"c:\dir\file.ts", &win_drive_root),
        Ok("dir/file.ts".to_string())
    );
    assert_eq!(
        normalize_path("/etc/passwd", &win_drive_root),
        Err(PathNormalizeError::ForeignAbsolutePath)
    );

    let default_opts = NormalizeOptions::default();
    assert_eq!(
        normalize_path("", &default_opts),
        Err(PathNormalizeError::Empty)
    );
    assert_eq!(
        normalize_path("a\0b", &default_opts),
        Err(PathNormalizeError::ContainsNul)
    );
    assert_eq!(
        normalize_path("../a.ts", &default_opts),
        Err(PathNormalizeError::EscapesRoot)
    );
    assert_eq!(
        normalize_path(
            "file://fileserver/share/repo/backend/unc.mts",
            &NormalizeOptions::default().with_strip_prefix(r"\\fileserver\share\repo")
        ),
        Ok("backend/unc.mts".to_string())
    );
    assert_eq!(
        normalize_path("file://fileserver/share/file.mts", &default_opts),
        Ok("//fileserver/share/file.mts".to_string())
    );
    assert_eq!(
        normalize_path("file:///%2A%2f%zz/a.ts", &default_opts),
        Ok("/*/%zz/a.ts".to_string())
    );
    assert_eq!(
        normalize_path(r"\\server", &default_opts),
        Err(PathNormalizeError::Empty)
    );
    assert_eq!(
        normalize_path(r"\\server\", &default_opts),
        Err(PathNormalizeError::Empty)
    );
    assert_eq!(
        normalize_path(r"\\server\share", &default_opts),
        Ok("//server/share".to_string())
    );
    assert_eq!(normalize_path("C:", &default_opts), Ok("C:/".to_string()));
    assert_eq!(
        normalize_path("c:/repo/src/a.ts", &default_opts),
        Ok("C:/repo/src/a.ts".to_string())
    );
    assert_eq!(
        normalize_path("C:/repo/src/a.ts", &default_opts),
        Ok("C:/repo/src/a.ts".to_string())
    );
    let merged_drives = parse_lcov_bytes(
        b"SF:C:/repo/src/a.ts\nDA:1,2\nend_of_record\nSF:c:/repo/src/a.ts\nDA:1,3\nend_of_record\n",
        &ParseOptions::default(),
    );
    assert!(merged_drives.diagnostics.is_empty());
    assert_eq!(merged_drives.report.len(), 1);
    assert_eq!(merged_drives.report.files["C:/repo/src/a.ts"].lines[&1], 5);

    assert_eq!(
        normalize_path("a\nb", &default_opts),
        Err(PathNormalizeError::ContainsLineBreak)
    );
    assert_eq!(
        normalize_path("file:///repo/src/a.ts%0ADA:99,1", &default_opts),
        Err(PathNormalizeError::ContainsLineBreak)
    );
    assert_eq!(
        normalize_path("file:///repo/src/a.ts%0D", &default_opts),
        Err(PathNormalizeError::ContainsLineBreak)
    );
    let crlf_url = parse_lcov_bytes(
        b"SF:file:///repo/src/a.ts%0ADA:99,1\nDA:1,1\nend_of_record\nSF:src/ok.ts\nDA:2,2\nend_of_record\n",
        &ParseOptions::default(),
    );
    assert_eq!(crlf_url.diagnostics.len(), 1);
    assert_eq!(
        crlf_url.diagnostics[0].kind,
        ParseDiagnosticKind::InvalidPath
    );
    assert_eq!(crlf_url.report.len(), 1);
    assert_eq!(crlf_url.report.files["src/ok.ts"].lines[&2], 2);

    let strict_posix = NormalizeOptions::default()
        .with_root("/repo")
        .with_strip_ci_work_prefix(false)
        .with_reject_outside_root(true);
    assert_eq!(
        normalize_path("/other/file.ts", &strict_posix),
        Err(PathNormalizeError::OutsideRoot)
    );

    let strict_with_default_ci_strip = NormalizeOptions::default()
        .with_root("/repo")
        .with_reject_outside_root(true);
    assert_eq!(
        normalize_path("/etc/work/a/a/secrets.ts", &strict_with_default_ci_strip),
        Err(PathNormalizeError::OutsideRoot)
    );
    assert_eq!(
        normalize_path(
            "/home/runner/work/other/other/outside.ts",
            &strict_with_default_ci_strip
        ),
        Err(PathNormalizeError::OutsideRoot)
    );
    assert_eq!(
        normalize_path(
            r"D:\a\_work\other\other\win_outside.ts",
            &strict_with_default_ci_strip
        ),
        Err(PathNormalizeError::ForeignAbsolutePath)
    );
    assert_eq!(
        normalize_path("/etc/work/a/a/secrets.ts", &default_opts),
        Ok("/etc/work/a/a/secrets.ts".to_string())
    );
    assert_eq!(
        normalize_path("/_work/repo/repo/src/root_work.ts", &default_opts),
        Ok("src/root_work.ts".to_string())
    );
    assert_eq!(
        normalize_path("/Users/runner/work/repo/repo/src/mac.ts", &default_opts),
        Ok("src/mac.ts".to_string())
    );
    assert_eq!(
        normalize_path(r"D:\a\work\work\src\a.ts", &default_opts),
        Ok("src/a.ts".to_string())
    );
    assert_eq!(
        normalize_path(r"D:\a\_work\_work\src\b.ts", &default_opts),
        Ok("src/b.ts".to_string())
    );

    let parsed_bypass = parse_lcov_bytes(
        &read_fixture_bytes("path_security_ci_work_bypass.lcov"),
        &ParseOptions::with_normalize(strict_with_default_ci_strip.clone()),
    );
    assert_eq!(parsed_bypass.report.len(), 1);
    assert_eq!(parsed_bypass.report.files["src/allowed.ts"].lines[&1], 4);
    assert_eq!(parsed_bypass.diagnostics.len(), 3);
    assert!(parsed_bypass
        .diagnostics
        .iter()
        .all(|d| d.kind == ParseDiagnosticKind::InvalidPath));
    insta::assert_snapshot!("path_security_ci_work_bypass", pretty_json(&parsed_bypass));

    assert_eq!(
        normalize_path("/repo/C:/a.ts", &strict_with_default_ci_strip),
        Err(PathNormalizeError::ForeignAbsolutePath)
    );

    for err in [
        PathNormalizeError::Empty,
        PathNormalizeError::ContainsNul,
        PathNormalizeError::ContainsLineBreak,
        PathNormalizeError::EscapesRoot,
        PathNormalizeError::ForeignAbsolutePath,
        PathNormalizeError::OutsideRoot,
    ] {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn strips_relative_nested_checkout_prefixes_after_ci_and_root_normalization() {
    let ci_nested = NormalizeOptions::default().with_strip_prefix("candidate-clients");
    assert_eq!(
        normalize_path(
            "/home/runner/work/vouchington-clients/vouchington-clients/candidate-clients/dotnet-clients/src/Foo.cs",
            &ci_nested
        ),
        Ok("dotnet-clients/src/Foo.cs".to_string())
    );
    assert_eq!(
        normalize_path(
            r"C:\a\vouchington-clients\vouchington-clients\candidate-clients\dotnet-clients\src\Foo.cs",
            &ci_nested
        ),
        Ok("dotnet-clients/src/Foo.cs".to_string())
    );
    assert_eq!(
        normalize_path(
            "/home/runner/work/vouchington-clients/vouchington-clients/other-dir/dotnet-clients/src/Foo.cs",
            &ci_nested
        ),
        Ok("other-dir/dotnet-clients/src/Foo.cs".to_string())
    );
    assert_eq!(
        normalize_path(
            "/home/runner/work/vouchington-clients/vouchington-clients/candidate-clients",
            &ci_nested
        ),
        Err(PathNormalizeError::Empty)
    );

    let root_nested = NormalizeOptions::default()
        .with_root("/workspace")
        .with_strip_prefix("candidate-clients");
    assert_eq!(
        normalize_path("/workspace/candidate-clients/src/Foo.cs", &root_nested),
        Ok("src/Foo.cs".to_string())
    );

    let strict_root = root_nested.with_reject_outside_root(true);
    assert_eq!(
        normalize_path("/outside/candidate-clients/src/Foo.cs", &strict_root),
        Err(PathNormalizeError::OutsideRoot)
    );

    let file_url_prefix = NormalizeOptions::default().with_strip_prefix("file:///ci/url-workspace");
    assert_eq!(
        normalize_path(
            "file:///ci/url-workspace/dotnet-clients/src/Foo.cs",
            &file_url_prefix
        ),
        Ok("dotnet-clients/src/Foo.cs".to_string())
    );
    assert_eq!(
        normalize_path(
            "/ci/url-workspace/dotnet-clients/src/Foo.cs",
            &file_url_prefix
        ),
        Ok("dotnet-clients/src/Foo.cs".to_string())
    );
}
