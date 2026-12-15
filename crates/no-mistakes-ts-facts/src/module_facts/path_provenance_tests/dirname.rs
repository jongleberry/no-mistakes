use super::*;

#[test]
fn dirname_parent_steps_require_a_direct_module_directory_reference() {
    let read = read("dirname-module.mjs");
    let direct = read.origin("readdirSync(dirname(import.meta.dirname))");
    assert_eq!(direct.segments, [".."]);
    assert!(!direct.inexact_components);
    let commonjs = read.origin("readdirSync(dirname(__dirname))");
    assert_eq!(commonjs.segments, [".."]);
    assert!(!commonjs.inexact_components);
    let alias = read.origin("readdirSync(dirname(base))");
    assert_eq!(alias.segments, [".."]);
    assert!(!alias.inexact_components);
    let nested = read.origin("readdirSync(path.dirname(path.dirname(import.meta.dirname)))");
    assert_eq!(nested.segments, ["..", ".."]);
    assert!(!nested.inexact_components);
    let nested_named = read.origin("readdirSync(dirname(dirname(import.meta.dirname)))");
    assert_eq!(nested_named.segments, ["..", ".."]);
    assert!(!nested_named.inexact_components);
    let file = read.origin("readdirSync(dirname(__filename))");
    assert_eq!(file.anchor, PathAnchor::Module);
    assert!(file.segments.is_empty());
    assert!(!file.inexact_components);
    for needle in [
        "readdirSync(dirname(dirname(import.meta.filename)))",
        "readdirSync(dirname(dirname(__filename)))",
        "readdirSync(dirname(dirname(fileURLToPath(import.meta.url))))",
        "readdirSync(dirname(dirname(moduleFile)))",
    ] {
        let origin = read.origin(needle);
        assert_eq!(origin.segments, [".."], "{needle}");
        assert!(!origin.inexact_components, "{needle}");
    }
    for needle in [
        "readdirSync(dirname(import.meta.url))",
        "readdirSync(dirname(dirname(import.meta.url)))",
        "readdirSync(dirname(moduleUrl))",
        "readdirSync(dirname(dirname(moduleUrl)))",
    ] {
        let origin = read.origin(needle);
        assert_eq!(origin.anchor, PathAnchor::Module, "{needle}");
        assert!(origin.segments.is_empty(), "{needle}");
        assert!(origin.inexact_components, "{needle}");
    }
    for needle in [
        "readdirSync(dirname(fileURLToPath(import.meta.url)))",
        "readdirSync(dirname(moduleFile))",
    ] {
        let converted = read.origin(needle);
        assert_eq!(converted.anchor, PathAnchor::Module, "{needle}");
        assert!(converted.segments.is_empty(), "{needle}");
        assert!(!converted.inexact_components, "{needle}");
    }
    let bare = read.origin("readdirSync(fileURLToPath(import.meta.url))");
    assert!(bare.inexact_components);
    let converted_directory = read.origin("readdirSync(fileURLToPath(dirname(import.meta.url)))");
    assert_eq!(converted_directory.anchor, PathAnchor::Module);
    assert!(converted_directory.segments.is_empty());
    assert!(!converted_directory.inexact_components);
    for needle in [
        "readdirSync(fileURLToPath(dirname(dirname(import.meta.url))))",
        "readdirSync(fileURLToPath(dirname(dirname(moduleUrl))))",
    ] {
        let converted = read.origin(needle);
        assert_eq!(converted.anchor, PathAnchor::Module, "{needle}");
        assert_eq!(converted.segments, [".."], "{needle}");
        assert!(!converted.inexact_components, "{needle}");
    }
    assert_eq!(
        read.origin("readdirSync(dirname())").anchor,
        PathAnchor::Unknown
    );
    assert!(
        read.origin("readdirSync(dirname(\"fixtures/.\"))")
            .inexact_components
    );
    assert!(
        !read
            .origin("readdirSync(dirname(\"fixtures/file.txt\"))")
            .inexact_components
    );
    for needle in [
        "readdirSync(dirname(`${import.meta.dirname}/.`))",
        "readdirSync(dirname(`${import.meta.dirname}`))",
        "readdirSync(dirname(plain()))",
        "readdirSync(dirname(here()))",
        "readdirSync(dirname(self()))",
    ] {
        let origin = read.origin(needle);
        assert_eq!(origin.anchor, PathAnchor::Module, "{needle}");
        assert!(origin.inexact_components, "{needle}");
        assert!(origin.segments.is_empty(), "{needle}");
    }
}
