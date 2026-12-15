use super::*;

// ── normalize_path ────────────────────────────────────────────────────

#[test]
fn normalize_path_preserves_parent_dir_at_root() {
    let p = normalize_path(Path::new("/a/../../b"));
    let s = p.to_string_lossy();
    assert!(s.contains("b"), "path should still reach b: {s}");
    assert!(!s.contains("a"), "a should have been popped: {s}");
}

#[test]
fn normalize_path_double_parent_from_root() {
    let p = normalize_path(Path::new("/../../b"));
    let s = p.to_string_lossy();
    assert!(s.contains("b"));
}

#[test]
fn normalize_path_drops_current_dir_components() {
    assert_eq!(normalize_path(Path::new("./a/./b")), Path::new("a/b"));
}

#[test]
fn normalize_path_preserves_unmatched_relative_parent_components() {
    assert_eq!(
        normalize_path(Path::new("../a/../../b")),
        Path::new("../../b")
    );
}

#[test]
fn normalize_path_preserves_root_and_root_parent_components() {
    assert_eq!(normalize_path(Path::new("/")), Path::new("/"));
    assert_eq!(normalize_path(Path::new("/a/../../b")), Path::new("/../b"));
    assert_eq!(normalize_path(Path::new("/../../b")), Path::new("/../../b"));
    assert_eq!(normalize_path(Path::new("")), Path::new(""));
}

#[cfg(windows)]
#[test]
fn normalize_path_preserves_windows_prefix_and_root_parent_components() {
    assert_eq!(
        normalize_path(Path::new(r"C:\a\..\..\b")),
        Path::new(r"C:\..\b")
    );
    assert_eq!(normalize_path(Path::new(r"C:\")), Path::new(r"C:\"));
}

#[cfg(unix)]
#[test]
fn normalize_path_preserves_non_utf8_normal_components() {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    let path = Path::new(OsStr::from_bytes(b"dir/\xff/file"));
    let normalized = normalize_path(path);
    assert_eq!(normalized.as_os_str().as_bytes(), b"dir/\xff/file");
}

#[test]
fn declaration_path_covers_every_typescript_declaration_suffix() {
    for file in ["types.d.ts", "types.d.mts", "types.d.cts"] {
        assert!(is_declaration_path(Path::new(file)), "{file}");
    }
    for file in ["types.ts", "types.mts", "types.cts", "types.d.tsx"] {
        assert!(!is_declaration_path(Path::new(file)), "{file}");
    }
}

#[test]
fn match_alias_captures_wildcard_segment() {
    assert_eq!(match_alias("@/*", "@/foo"), Some("foo".to_string()));
}
