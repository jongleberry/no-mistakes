use super::super::config::{Language, Options};
use super::{classify_literal, extend, scan_source, PathKind};

#[test]
fn extend_and_classify_literal_cover_root_temp_and_relative_paths() {
    let dirs = ["fixtures", "testdata"];
    assert_eq!(
        extend(PathKind::Root("cwd", 0), "./fixtures/a/../b", &dirs),
        PathKind::Root("cwd", 2)
    );
    assert_eq!(
        extend(PathKind::Root("cwd", 1), "../..", &dirs),
        PathKind::Root("cwd", 0)
    );
    assert_eq!(
        extend(PathKind::OwnedTemp(0), "sub/..", &dirs),
        PathKind::OwnedTemp(0)
    );
    assert_eq!(
        extend(PathKind::OwnedTemp(0), "..", &dirs),
        PathKind::Root("parent of owned temp dir", 0)
    );
    assert_eq!(extend(PathKind::Other, "a", &dirs), PathKind::Other);
    assert_eq!(
        classify_literal("./foo", &dirs),
        PathKind::Root("relative live path", 0)
    );
    assert_eq!(
        classify_literal("fixtures/a", &dirs),
        PathKind::Root("path literal", 2)
    );
    assert_eq!(classify_literal("/abs/dir", &dirs), PathKind::Other);
    assert_eq!(
        classify_literal("sub/dir", &dirs),
        PathKind::Root("relative live path", 0)
    );
    assert!(classify_literal("*/fixtures/*", &dirs).is_live().is_some());
    assert!(classify_literal("**/fixtures/*.go", &dirs)
        .is_live()
        .is_some());
    assert!(classify_literal("[a-z]/fixtures/*", &dirs)
        .is_live()
        .is_some());
    assert!(classify_literal("fixtures/*", &dirs).is_live().is_none());
}

#[test]
fn go_eval_handles_getwd_tempdir_join_and_helpers() {
    let opts = Options::default();
    let src = r#"
package p
import (
    "os"
    "path/filepath"
    "testing"
)
func helperDir() string {
    d, _ := os.Getwd()
    return d
}
func TestPaths(t *testing.T) {
    wd := helperDir()
    _, _ = os.ReadDir(wd)
    _, _ = os.ReadDir(os.TempDir())
    _, _ = os.ReadDir(filepath.Join(t.TempDir(), "sub"))
    _, _ = os.ReadDir(filepath.Join(os.TempDir(), "x"))
    _, _ = os.ReadDir(filepath.Join(os.TempDir(), unknown()))
}
"#;
    let (findings, unanalyzable) = scan_source(Language::Go, "p_test.go".into(), src, &opts);
    assert!(unanalyzable.is_empty(), "{unanalyzable:?}");
    assert!(findings.len() >= 3, "{findings:?}");
}

#[test]
fn native_invalid_syntax_reports_unanalyzable() {
    let opts = Options::default();
    for (lang, bad) in [
        (Language::Go, "package p\nfunc TestBad( {"),
        (Language::Csharp, "class C { void M( {"),
        (Language::Swift, "import Foundation\nfunc f( {"),
    ] {
        let (_, unanalyzable) = scan_source(lang, "bad".into(), bad, &opts);
        assert_eq!(unanalyzable.len(), 1, "{lang:?}: {unanalyzable:?}");
    }
}
