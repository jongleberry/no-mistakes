use super::os::{lexical_relative_from_strings, relative_display_from_strings};
use super::os_native::{parse_native_relative, OsPathSyntax};
use super::*;
use std::borrow::Borrow;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

#[test]
fn parses_and_normalizes_separators_dots_and_root() {
    assert_eq!(RepoPath::parse("").unwrap(), RepoPath::root());
    assert_eq!(RepoPath::parse(".").unwrap(), RepoPath::root());
    assert_eq!(RepoPath::parse("./").unwrap(), RepoPath::root());
    assert!(RepoPath::root().is_root());
    assert_eq!(RepoPath::root().as_str(), "");
    assert_eq!(RepoPath::root().display_or_dot(), ".");

    let p = RepoPath::parse(r".\src\\nested/../file.test.ts/").unwrap();
    assert_eq!(p.as_str(), "src/file.test.ts");
    assert_eq!(p.display_or_dot(), "src/file.test.ts");
    assert_eq!(p.file_name(), Some("file.test.ts"));
    assert_eq!(p.extension(), Some("ts"));
    assert_eq!(p.clone().into_string(), "src/file.test.ts");
}

#[test]
fn rejects_absolute_and_escaping_paths() {
    assert_eq!(RepoPath::parse("/etc/passwd"), Err(RepoPathError::Absolute));
    assert_eq!(
        RepoPath::parse(r"\\server\share\a"),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        RepoPath::parse(r"C:\repo\a.ts"),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        RepoPath::parse("D:/repo/a.ts"),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(RepoPath::parse("C:other"), Err(RepoPathError::Absolute));
    assert_eq!(RepoPath::parse("C:legacy/.."), Err(RepoPathError::Absolute));
    assert_eq!(
        RepoPath::parse("./C:legacy/.."),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        RepoPath::parse("a/../C:other"),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        RepoPath::parse("a/../C:legacy/.."),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        RepoPath::parse("src").unwrap().join("../C:legacy/.."),
        Err(RepoPathError::Absolute)
    );
    let colon = RepoPath::parse("src/v:1/legacy.js").unwrap();
    assert_eq!(colon.as_str(), "src/v:1/legacy.js");
    assert_eq!(
        RepoPath::parse("src")
            .unwrap()
            .join("v:1/legacy.js")
            .unwrap()
            .as_str(),
        "src/v:1/legacy.js"
    );
    let sep = std::path::MAIN_SEPARATOR_STR;
    assert_eq!(
        colon.to_os_path(Path::new("/repo")),
        PathBuf::from(format!("/repo{sep}src{sep}v:1{sep}legacy.js"))
    );
    assert_eq!(
        colon.to_os_path(Path::new("/")),
        PathBuf::from(format!("/src{sep}v:1{sep}legacy.js"))
    );
    assert_eq!(
        colon.to_os_path(Path::new("")),
        PathBuf::from(format!("src{sep}v:1{sep}legacy.js"))
    );
    assert_eq!(
        RepoPath::parse("../outside.ts"),
        Err(RepoPathError::EscapesRoot)
    );
    assert_eq!(
        RepoPath::parse(r"src\..\../outside.ts"),
        Err(RepoPathError::EscapesRoot)
    );
    assert!(!RepoPathError::Absolute.to_string().is_empty());
    assert!(!RepoPathError::EscapesRoot.to_string().is_empty());
}

#[test]
fn parent_file_name_extension_and_join_behave_consistently() {
    assert_eq!(RepoPath::root().parent(), None);
    assert_eq!(RepoPath::root().file_name(), None);
    assert_eq!(RepoPath::root().extension(), None);

    let top = RepoPath::parse("Cargo.toml").unwrap();
    assert_eq!(top.parent(), Some(RepoPath::root()));
    assert_eq!(top.file_name(), Some("Cargo.toml"));
    assert_eq!(top.extension(), Some("toml"));

    let dotfile = RepoPath::parse(".gitignore").unwrap();
    assert_eq!(dotfile.file_name(), Some(".gitignore"));
    assert_eq!(dotfile.extension(), None);

    let dir = RepoPath::parse("src/rules").unwrap();
    assert_eq!(
        dir.join("../utils/mod.rs").unwrap().as_str(),
        "src/utils/mod.rs"
    );
    assert_eq!(
        RepoPath::root().join("./web/page.tsx").unwrap().as_str(),
        "web/page.tsx"
    );
    assert_eq!(dir.join("/abs"), Err(RepoPathError::Absolute));
    assert_eq!(dir.join("../../../out"), Err(RepoPathError::EscapesRoot));
}

#[test]
fn containment_segments_and_case_behavior_are_os_neutral() {
    let dir = RepoPath::parse("src/app").unwrap();
    let child = RepoPath::parse("src/app/route.ts").unwrap();
    let sibling = RepoPath::parse("src/apple/route.ts").unwrap();

    assert!(RepoPath::root().contains(&child));
    assert!(dir.contains(&dir));
    assert!(dir.contains(&child));
    assert!(!dir.contains(&sibling));

    assert!(child.starts_with_dir("./src/app/"));
    assert!(!sibling.starts_with_dir("src/app"));
    assert!(!child.starts_with_dir("../outside"));

    assert!(child.has_segment("app"));
    assert!(child.has_segment("route.ts"));
    assert!(!child.has_segment("ap"));
    assert!(!RepoPath::root().has_segment(""));

    let upper = RepoPath::parse("SRC/App/Route.ts").unwrap();
    assert_ne!(child, upper);
    assert!(child.eq_ignore_ascii_case(&upper));
    let mut set = BTreeSet::new();
    set.insert(upper);
    set.insert(child);
    assert_eq!(set.len(), 2);
}

#[test]
fn trait_impls_and_serde_enforce_invariants() {
    let p: RepoPath = "./a\\b.rs".parse().unwrap();
    assert_eq!(p.as_ref(), "a/b.rs");
    let borrowed: &str = p.borrow();
    assert_eq!(borrowed, "a/b.rs");
    assert_eq!(p.to_string(), "a/b.rs");
    assert_eq!(RepoPath::try_from("a/b.rs").unwrap(), p);
    assert_eq!(RepoPath::try_from(String::from("a/b.rs")).unwrap(), p);

    let json = serde_json::to_string(&p).unwrap();
    assert_eq!(json, r#""a/b.rs""#);
    assert_eq!(serde_json::from_str::<RepoPath>(&json).unwrap(), p);
    assert!(serde_json::from_str::<RepoPath>(r#""/abs/path""#).is_err());
    assert!(serde_json::from_str::<RepoPath>(r#""../escape""#).is_err());
}

#[test]
fn posix_helpers_match_expected_relative_and_dirname_semantics() {
    assert_eq!(
        RepoPath::normalize_posix_relative(".github/workflows/./reusable.yml"),
        ".github/workflows/reusable.yml"
    );
    assert_eq!(
        RepoPath::normalize_posix_relative(".github/workflows/../actions/reusable.yml"),
        ".github/actions/reusable.yml"
    );
    assert_eq!(
        RepoPath::normalize_posix_relative("../outside.yml"),
        "../outside.yml"
    );
    assert_eq!(RepoPath::normalize_posix_relative("src/../.."), "..");
    assert_eq!(
        RepoPath::normalize_posix_relative(r"src/\[locale\]/./*.tsx"),
        r"src/\[locale\]/*.tsx"
    );
    assert_eq!(RepoPath::normalize_posix_relative(""), ".");

    assert_eq!(
        RepoPath::dirname_posix(".github/workflows/ci.yml"),
        ".github/workflows"
    );
    assert_eq!(RepoPath::dirname_posix("a/b/c"), "a/b");
    assert_eq!(RepoPath::dirname_posix("/root"), "/");
    assert_eq!(RepoPath::dirname_posix("ci.yml"), ".");
}

#[test]
fn native_relative_parsing_follows_host_separator_and_drive_syntax() {
    let colon = parse_native_relative("v:1/legacy.js", OsPathSyntax::Posix).unwrap();
    assert_eq!(colon.as_str(), "v:1/legacy.js");
    assert_eq!(
        parse_native_relative("v:1/legacy.js", OsPathSyntax::Windows),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        parse_native_relative(r"src\file.ts", OsPathSyntax::Posix)
            .unwrap()
            .as_str(),
        r"src\file.ts"
    );
    assert_eq!(
        parse_native_relative(r"src\file.ts", OsPathSyntax::Windows)
            .unwrap()
            .as_str(),
        "src/file.ts"
    );
    assert_eq!(
        parse_native_relative("../outside.ts", OsPathSyntax::Posix),
        Err(RepoPathError::EscapesRoot)
    );
}

#[cfg(unix)]
#[test]
fn unix_os_boundaries_accept_colons_and_preserve_literal_backslashes() {
    let root = Path::new("/repo");
    let colon = RepoPath::from_os_path(root, Path::new("/repo/v:1/legacy.js")).unwrap();
    assert_eq!(colon.as_str(), "v:1/legacy.js");

    let backslash = RepoPath::from_os_path(root, Path::new(r"/repo/src/sub\../legacy.js")).unwrap();
    assert_eq!(backslash.as_str(), r"src/sub\../legacy.js");
    assert_eq!(
        RepoPath::from_relative_os_path(Path::new(r"src\file.ts"))
            .unwrap()
            .as_str(),
        r"src\file.ts"
    );
    assert_eq!(
        RepoPath::slash_os_display(Path::new(r"src\file.ts")),
        r"src\file.ts"
    );
    assert_eq!(
        RepoPath::relative_os_display(root, Path::new(r"/repo/src/sub\../legacy.js")),
        r"src/sub\../legacy.js"
    );
    let serialized = RepoPath::from_relative_os_path(Path::new(r"src\file.ts")).unwrap();
    let json = serde_json::to_string(&serialized).unwrap();
    assert_eq!(serde_json::from_str::<RepoPath>(&json).unwrap(), serialized);
}

#[test]
fn os_boundaries_handle_posix_windows_verbatim_unc_and_outside_paths() {
    let root = Path::new("/repo");
    let nested = RepoPath::from_os_path(root, Path::new("/repo/web/../web/app/route.ts")).unwrap();
    assert_eq!(nested.as_str(), "web/app/route.ts");
    assert_eq!(
        nested.to_os_path(root),
        PathBuf::from("/repo")
            .join("web")
            .join("app")
            .join("route.ts")
    );
    assert_eq!(RepoPath::root().to_os_path(root), root);
    assert_eq!(
        RepoPath::from_relative_os_path(Path::new("src/lib.rs"))
            .unwrap()
            .as_str(),
        "src/lib.rs"
    );
    assert_eq!(
        RepoPath::from_root_or_relative(root, "/repo/src/lib.rs")
            .unwrap()
            .as_str(),
        "src/lib.rs"
    );
    assert_eq!(
        RepoPath::from_root_or_relative(root, "./src/lib.rs")
            .unwrap()
            .as_str(),
        "src/lib.rs"
    );
    assert_eq!(
        RepoPath::slash_os_display(Path::new("a/b/c.ts")),
        "a/b/c.ts"
    );

    assert_eq!(
        RepoPath::relative_os_display(root, Path::new("/outside/file.ts")),
        "/outside/file.ts"
    );

    // Moved Windows & POSIX root/outside path cases tested unconditionally on all hosts:
    assert_eq!(
        relative_display_from_strings("/", "/other/file.ts", OsPathSyntax::Posix),
        "other/file.ts"
    );
    assert_eq!(
        relative_display_from_strings(r"C:\", r"Z:\other\file.ts", OsPathSyntax::Windows),
        "Z:/other/file.ts"
    );
    assert_eq!(
        relative_display_from_strings("", "a/b.ts", OsPathSyntax::Posix),
        "a/b.ts"
    );
    assert_eq!(
        relative_display_from_strings("/repo", "/repo", OsPathSyntax::Posix),
        ""
    );
    assert_eq!(
        lexical_relative_from_strings(
            r"\\?\C:\repo",
            r"C:\repo\src\..\a.ts",
            OsPathSyntax::Windows,
        )
        .unwrap(),
        "a.ts"
    );
    assert_eq!(
        lexical_relative_from_strings(
            r"\\?\UNC\srv\share\repo",
            r"\\?\UNC\srv\share\repo\b.ts",
            OsPathSyntax::Windows,
        )
        .unwrap(),
        "b.ts"
    );
    assert_eq!(
        lexical_relative_from_strings(".", "./src/a.ts", OsPathSyntax::Posix).unwrap(),
        "src/a.ts"
    );
    assert_eq!(
        lexical_relative_from_strings("repo", "repo", OsPathSyntax::Posix).unwrap(),
        ""
    );
    assert_eq!(
        lexical_relative_from_strings("/repo", "/other/file.ts", OsPathSyntax::Posix),
        Err(RepoPathError::Absolute)
    );
    assert_eq!(
        lexical_relative_from_strings("repo", "other/file.ts", OsPathSyntax::Posix),
        Err(RepoPathError::EscapesRoot)
    );
    assert_eq!(OsPathSyntax::Posix.normalize("a/../../b"), "../b");
    #[cfg(unix)]
    assert_eq!(
        RepoPath::parse("src/a.ts")
            .unwrap()
            .to_os_path(Path::new(r"/repo\")),
        PathBuf::from(r"/repo\/src/a.ts")
    );
}

#[test]
fn resolve_os_path_preserves_in_root_absolute_and_parent_relative_paths() {
    let root = if cfg!(windows) {
        Path::new(r"C:\repo")
    } else {
        Path::new("/repo")
    };
    let (in_root_abs, outside_abs) = if cfg!(windows) {
        (r"C:\repo\src\a.ts", r"C:\outside\a.ts")
    } else {
        ("/repo/src/a.ts", "/outside/a.ts")
    };
    assert_eq!(
        RepoPath::resolve_os_path(root, "src\\a.ts"),
        root.join("src").join("a.ts")
    );
    assert_eq!(
        RepoPath::resolve_os_path(root, in_root_abs),
        root.join("src").join("a.ts")
    );
    assert_eq!(
        RepoPath::resolve_os_path(root, outside_abs),
        PathBuf::from(outside_abs)
    );
    assert_eq!(
        RepoPath::resolve_os_path(root, "../shared/Button.tsx"),
        root.join("../shared/Button.tsx")
    );
    assert_eq!(
        RepoPath::resolve_os_path(root, r"..\shared\Button.tsx"),
        root.join("../shared/Button.tsx")
    );
    #[cfg(unix)]
    {
        let mut expected = root.to_path_buf();
        expected.push(std::ffi::OsStr::new(r"\Button.tsx"));
        assert_eq!(RepoPath::resolve_os_path(root, r"\Button.tsx"), expected);
    }
}

#[cfg(unix)]
#[test]
fn cli_target_resolution_preserves_symlinked_parent_traversal() {
    let fixture = crate::test_support::materialize_saved_fixture(
        &PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../fixtures/invocation/repo-path-symlink"),
    );
    let root = fixture.path();
    let lexical_target = root.join("Button.tsx").canonicalize().unwrap();
    let symlink_target = root.join("real/Button.tsx").canonicalize().unwrap();
    assert_ne!(lexical_target, symlink_target);

    let candidate = cli_target::resolve_cli_target_os_path(root, "link/../Button.tsx");
    assert!(candidate.exists());
    assert_eq!(candidate.canonicalize().unwrap(), symlink_target);
}

#[test]
fn slash_portable_cow_borrows_clean_utf8_and_allocates_for_backslashes() {
    let borrowed = RepoPath::slash_portable_cow(Path::new("src/app.ts"));
    assert!(matches!(borrowed, std::borrow::Cow::Borrowed("src/app.ts")));

    let owned = RepoPath::slash_portable_cow(Path::new(r"src\app.ts"));
    assert!(matches!(owned, std::borrow::Cow::Owned(ref text) if text == "src/app.ts"));

    #[cfg(unix)]
    {
        use std::ffi::OsString;
        use std::os::unix::ffi::OsStringExt;

        let path = PathBuf::from(OsString::from_vec(vec![b'a', b'\\', 0x80]));
        let cow = RepoPath::slash_portable_cow(&path);
        assert!(matches!(cow, std::borrow::Cow::Owned(_)));
        assert_eq!(cow.as_ref(), RepoPath::slash_portable_display(&path));
    }
}

#[test]
fn expand_native_dir_placeholder_preserves_verbatim_windows_prefixes_and_no_match() {
    assert_eq!(
        RepoPath::expand_native_dir_placeholder(
            "src/app.ts",
            "${configDir}",
            Path::new(r"\\?\C:\repo")
        ),
        "src/app.ts"
    );
    assert_eq!(
        RepoPath::expand_native_dir_placeholder(
            "${configDir}/src/*",
            "${configDir}",
            Path::new(r"\\?\C:\repo")
        ),
        r"\\?\C:\repo/src/*"
    );
    assert_eq!(
        RepoPath::expand_native_dir_placeholder(
            "${configDir}/src/*",
            "${configDir}",
            Path::new("/repo/app")
        ),
        "/repo/app/src/*"
    );
}

#[test]
fn resolve_native_path_joins_relative_and_keeps_absolute_host_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    let rel = Path::new("sub/tsconfig.json");
    assert_eq!(RepoPath::resolve_native_path(root, rel), root.join(rel));

    let other = tempfile::tempdir().unwrap();
    let abs = other.path().join("tsconfig.json");
    assert_eq!(RepoPath::resolve_native_path(root, &abs), abs);
}
