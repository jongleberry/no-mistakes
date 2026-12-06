use super::*;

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
