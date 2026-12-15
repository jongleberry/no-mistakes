use super::*;

#[test]
fn node_tmpdir_uses_host_primary_variable_without_changing_direct_env_reads() {
    let read = read("platform-tmpdir.mjs");
    let expected_primary =
        ["TMPDIR", "TEMP"][usize::from(no_mistakes_invocation::platform::path::is_windows_host())];
    assert_eq!(
        read.origin("readdirSync(tmpdir())").env.as_deref(),
        Some(expected_primary)
    );
    for name in ["TMPDIR", "TEMP"] {
        assert_eq!(
            read.origin(&format!("readdirSync(process.env.{name})"))
                .env
                .as_deref(),
            Some(name)
        );
    }
}

#[test]
fn dirname_preserves_parent_escapes_and_cancels_only_known_children() {
    let read = read("parent-tmpdir.mjs");
    assert_eq!(
        read.origin("readdirSync(dirname(tmpdir()))").segments,
        [".."]
    );
    assert_eq!(
        read.origin("readdirSync(dirname(dirname(tmpdir())))")
            .segments,
        ["..", ".."]
    );
    assert!(read
        .origin("readdirSync(dirname(join(tmpdir(),")
        .segments
        .is_empty());
    assert_eq!(
        read.origin("readdirSync(dirname(dirname(join(tmpdir(),")
            .segments,
        [".."]
    );
    assert_eq!(
        read.origin("readdirSync(dirname(process.env.TMPDIR))")
            .segments,
        [".."]
    );
    assert_eq!(read.origin("readdirSync(dirname(owned))").segments, [".."]);
    assert_eq!(
        read.origin("readdirSync(dirname(join(owned,").anchor,
        PathAnchor::Temp
    );
}

#[test]
fn module_url_dirname_requires_a_filesystem_conversion() {
    let read = read("module-url.mjs");
    for input in ["import.meta.url", "url"] {
        let bare = read.origin(&format!("readdirSync(dirname({input}))"));
        assert_eq!(bare.anchor, PathAnchor::Unknown, "{input}");
        let converted = read.origin(&format!("readdirSync(fileURLToPath(dirname({input})))"));
        assert_eq!(converted.anchor, PathAnchor::Module);
        assert!(converted.segments.is_empty());
        assert!(!converted.inexact_components);
    }
    let native = read.origin("readdirSync(dirname(fileURLToPath(import.meta.url)))");
    assert_eq!(native.anchor, PathAnchor::Module);
    assert!(!native.inexact_components);

    let directory = read.origin("readdirSync(fileURLToPath(directoryUrl))");
    assert_eq!(directory.anchor, PathAnchor::Module);
    assert!(!directory.inexact_components);
    assert_eq!(
        read.origin("readdirSync(directoryUrl)").anchor,
        PathAnchor::Unknown
    );

    let parent = read.origin("readdirSync(dirname(import.meta.dirname))");
    assert_eq!(parent.anchor, PathAnchor::Module);
    assert_eq!(parent.segments, [".."]);
    let child = read.origin("readdirSync(fileURLToPath(new URL(");
    assert_eq!(child.anchor, PathAnchor::Module);
    assert_eq!(child.segments, ["fixtures"]);
    assert!(!child.inexact_components);
}
