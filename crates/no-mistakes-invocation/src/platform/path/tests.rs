use super::rebuild::{
    append_component_lexically, is_windows_drive_prefixed,
    push_without_prefix_reset_with_windows_syntax, work::REBUILDS,
};
use super::*;
use std::ffi::OsStr;

#[test]
fn decodes_os_bytes_according_to_host_path_semantics() {
    assert_eq!(
        path_from_os_bytes_lossy(b"src/main.ts"),
        Path::new("src/main.ts")
    );
    assert_eq!(
        path_from_os_bytes_strict(b"src/main.ts"),
        Some(PathBuf::from("src/main.ts"))
    );

    let invalid_utf8 = b"src/\xff.ts";
    #[cfg(unix)]
    {
        use std::os::unix::ffi::OsStrExt;
        assert_eq!(
            path_from_os_bytes_lossy(invalid_utf8)
                .as_os_str()
                .as_bytes(),
            invalid_utf8
        );
        assert_eq!(
            path_from_os_bytes_strict(invalid_utf8)
                .unwrap()
                .as_os_str()
                .as_bytes(),
            invalid_utf8
        );
    }
    #[cfg(not(unix))]
    {
        assert_eq!(
            path_from_os_bytes_lossy(invalid_utf8),
            PathBuf::from("src/\u{FFFD}.ts")
        );
        assert_eq!(path_from_os_bytes_strict(invalid_utf8), None);
    }
}

#[test]
fn strips_verbatim_prefix_when_applicable_and_converts_separators() {
    assert_eq!(
        strip_verbatim_os_prefix(Path::new("/repo/packages/app/index.d.ts")),
        PathBuf::from("/repo/packages/app/index.d.ts")
    );
    #[cfg(windows)]
    {
        assert_eq!(
            strip_verbatim_os_prefix(Path::new(r"\\?\C:\repo\app\index.d.ts")),
            PathBuf::from(r"C:\repo\app\index.d.ts")
        );
        assert_eq!(
            strip_verbatim_os_prefix(Path::new(r"\\?\UNC\server\share\app\index.d.ts")),
            PathBuf::from(r"\\server\share\app\index.d.ts")
        );
        assert_eq!(
            os_path_to_slash_string(Path::new(r"dir\sub\file.ts")),
            "dir/sub/file.ts"
        );
    }
    #[cfg(not(windows))]
    {
        assert_eq!(
            os_path_to_slash_string(Path::new(r"dir\sub/file.ts")),
            r"dir\sub/file.ts"
        );
    }
}

#[test]
fn normalize_os_path_resolves_dot_segments_without_touching_the_filesystem() {
    assert_eq!(
        normalize_os_path(Path::new("/repo/src/../dist/./index.js")),
        PathBuf::from("/repo/dist/index.js")
    );
    assert_eq!(
        normalize_os_path(Path::new("../src/../dist")),
        PathBuf::from("../dist")
    );
    assert_eq!(
        normalize_os_path(Path::new("/../outside")),
        PathBuf::from("/../outside")
    );
}

#[test]
fn windows_drive_prefixed_components_use_lexical_append() {
    assert!(is_windows_drive_prefixed(OsStr::new("D:")));
    assert!(is_windows_drive_prefixed(OsStr::new("d:bar.yaml")));
    assert!(!is_windows_drive_prefixed(OsStr::new("dd:bar.yaml")));
    assert!(!is_windows_drive_prefixed(OsStr::new("bar.yaml")));

    let separator = std::path::MAIN_SEPARATOR_STR;
    let mut path = PathBuf::from("foo");
    push_without_prefix_reset_with_windows_syntax(&mut path, OsStr::new("D:"), true);
    assert_eq!(
        path,
        PathBuf::from(format!("foo{separator}D:")),
        "drive-prefixed component must append beneath the existing path"
    );
    push_without_prefix_reset_with_windows_syntax(&mut path, OsStr::new("bar.yaml"), true);
    assert_eq!(
        path,
        PathBuf::from(format!("foo{separator}D:{separator}bar.yaml"))
    );

    let mut empty = PathBuf::new();
    append_component_lexically(&mut empty, OsStr::new("D:"));
    assert_eq!(empty, PathBuf::from(format!(".{separator}D:")));
    let mut trailing = PathBuf::from(format!("foo{separator}"));
    append_component_lexically(&mut trailing, OsStr::new("D:"));
    assert_eq!(trailing, PathBuf::from(format!("foo{separator}D:")));
}

#[test]
fn normalize_os_path_spells_equal_paths_the_same() {
    for (spelled, normal) in [
        ("/repo/src/index.ts", "/repo/src/index.ts"),
        ("src/.hidden/..name", "src/.hidden/..name"),
        ("/repo//src/", "/repo/src"),
        ("/repo/src/.", "/repo/src"),
        ("src/", "src"),
        ("./src", "src"),
        ("/", "/"),
        (".", ""),
        ("", ""),
    ] {
        let actual = normalize_os_path(Path::new(spelled));
        // `Path` equality ignores repeated and trailing slashes.
        let actual = os_path_to_slash_string(&actual);
        assert_eq!(actual, normal, "{spelled:?}");
    }
}

#[test]
fn normalize_os_path_rebuilds_only_a_path_that_is_not_normal() {
    let rebuilds = |path: &str| {
        REBUILDS.set(0);
        normalize_os_path(Path::new(path));
        REBUILDS.get()
    };
    for normal in ["/repo/src/index.ts", "src/index.ts", "src/.hidden/..name"] {
        // Windows rebuilds every path to rewrite its separators.
        assert_eq!(rebuilds(normal), usize::from(is_windows_host()), "{normal}");
    }
    for other in ["/repo/src/../index.ts", "./src", "/repo//src", "src/"] {
        assert_eq!(rebuilds(other), 1, "{other}");
    }
}

#[test]
fn cow_path_helpers_borrow_already_normal_utf8_paths() {
    let slash = os_path_to_slash_cow(Path::new("src/main.ts"));
    assert!(matches!(slash, Cow::Borrowed("src/main.ts")));

    let normal = normalize_os_path_cow(Path::new("/repo/src/main.ts"));
    #[cfg(not(windows))]
    assert!(matches!(normal, Cow::Borrowed(_)));
    #[cfg(windows)]
    assert!(matches!(normal, Cow::Owned(_)));

    let dirty = normalize_os_path_cow(Path::new("/repo/./src/main.ts"));
    assert!(matches!(dirty, Cow::Owned(_)));
    assert_eq!(dirty.as_ref(), Path::new("/repo/src/main.ts"));
}

#[test]
fn strip_os_path_prefix_matches_std_path_semantics() {
    for (path, prefix) in [
        ("/repo/src/main.ts", "/repo"),
        ("/repo", "/repo"),
        ("/repo-other/src", "/repo"),
        ("/repo/src/main.ts", "/repo/src/main.ts"),
        ("repo/src/main.ts", "repo"),
        ("/repo//src/main.ts", "/repo"),
        ("/repo/src/main.ts", "/repo/"),
        ("/repo/./src/main.ts", "/repo"),
    ] {
        let path = Path::new(path);
        let prefix = Path::new(prefix);
        assert_eq!(
            strip_os_path_prefix(path, prefix),
            path.strip_prefix(prefix).ok(),
            "{path:?} strip {prefix:?}"
        );
        assert_eq!(
            os_path_starts_with(path, prefix),
            path.starts_with(prefix),
            "{path:?} starts {prefix:?}"
        );
    }
    assert_eq!(
        strip_os_path_prefix(Path::new("/repo/src/main.ts"), Path::new("/repo")),
        Some(Path::new("src/main.ts"))
    );

    #[cfg(unix)]
    {
        assert_eq!(
            plain_os_path_bytes(Path::new("/repo/src/main.ts")),
            Some(&b"/repo/src/main.ts"[..])
        );
        assert_eq!(plain_os_path_bytes(Path::new("/repo/./src")), None);
    }
    #[cfg(windows)]
    assert_eq!(plain_os_path_bytes(Path::new("src/main.ts")), None);
}

#[test]
fn normalized_strip_prefix_matches_std_path_semantics() {
    for (path, prefix) in [
        ("/repo/src/main.ts", "/repo"),
        ("/repo", "/repo"),
        ("/repo-other/src", "/repo"),
        ("repo/src/main.ts", "repo"),
        ("/repo/src/main.ts", "/"),
        ("/", "/"),
        ("../repo/src", "../repo"),
        ("../repo/src", ".."),
    ] {
        let path = normalize_os_path(Path::new(path));
        let prefix = normalize_os_path(Path::new(prefix));
        assert_eq!(
            strip_normalized_os_path_prefix(&path, &prefix),
            path.strip_prefix(&prefix).ok(),
            "{path:?} strip {prefix:?}"
        );
        assert_eq!(
            normalized_os_path_starts_with(&path, &prefix),
            path.starts_with(&prefix),
            "{path:?} starts {prefix:?}"
        );
    }
}

#[cfg(windows)]
#[test]
fn normalize_os_path_keeps_interior_windows_drive_prefixes_contained() {
    assert_eq!(
        normalize_os_path(Path::new("./foo/D:/bar.yaml")),
        PathBuf::from(r"foo\D:\bar.yaml")
    );
    assert_eq!(
        normalize_os_path(Path::new("./foo/D:bar.yaml")),
        PathBuf::from(r"foo\D:bar.yaml")
    );
    assert_eq!(
        normalize_os_path(Path::new("./D:bar.yaml")),
        PathBuf::from(r".\D:bar.yaml")
    );
    assert_eq!(
        normalize_os_path(Path::new("foo/../D:/bar.yaml")),
        PathBuf::from(r".\D:\bar.yaml")
    );
    assert_eq!(
        normalize_os_path(Path::new("./D:/../foo.ts")),
        PathBuf::from("foo.ts")
    );
    assert_eq!(
        normalize_os_path(Path::new("./D:/E:/../foo.ts")),
        PathBuf::from(r".\D:\foo.ts")
    );
    assert_eq!(
        normalize_os_path(Path::new("C:D:bar.yaml")),
        PathBuf::from("C:D:bar.yaml")
    );

    let root = Path::new(r"C:\repo");
    let rooted = normalize_os_path(Path::new(r"C:\repo\foo\D:\bar.yaml"));
    assert_eq!(rooted, PathBuf::from(r"C:\repo\foo\D:\bar.yaml"));
    assert!(rooted.starts_with(root));
}

#[test]
fn normalizes_visible_paths_only_when_needed() {
    let clean = Path::new("/repo/src/index.ts");
    let dotty = Path::new("/repo/src/../dist/index.js");
    let mut called = 0usize;
    let out_clean = normalize_visible_os_path(clean, |path| {
        called += 1;
        path.to_path_buf()
    });
    assert_eq!(out_clean, clean);
    #[cfg(windows)]
    assert_eq!(called, 1);
    #[cfg(not(windows))]
    assert_eq!(called, 0);

    let mut dotty_called = false;
    let out_dotty = normalize_visible_os_path(dotty, |path| {
        dotty_called = true;
        path.to_path_buf()
    });
    assert!(dotty_called);
    assert_eq!(out_dotty, dotty);
    assert_eq!(is_windows_host(), cfg!(windows));
}

#[test]
fn metadata_success_proves_spelling_only_on_case_sensitive_hosts() {
    assert_eq!(
        metadata_proves_path_spelling(),
        cfg!(not(any(windows, target_os = "macos")))
    );
}
