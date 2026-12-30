use super::*;
use crate::codebase::rules::test_no_duplicate_bodies;

#[test]
fn duplicate_body_caches_a_negative_directive_scan() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join(
            "../../test-cases/rules/test-no-duplicate-bodies/review/directive-cache/no-directives.test.js",
        )
        .canonicalize()
        .unwrap();
    let sources = SourceStore::new(Arc::new(super::super::FileInventory::from_paths(
        std::slice::from_ref(&path),
    )));
    let comments = sources.suppressions_for_path(&path).unwrap();
    for line in [1, 2] {
        assert!(comments
            .matching(test_no_duplicate_bodies::RULE_ID, Some(line), true)
            .is_none());
    }
    assert_eq!(comments.has_javascript_directive.get(), Some(&false));
    assert!(comments.javascript.get().is_none());
}

fn fixture_dir(twin: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/utf16-disable")
        .join(twin)
        .canonicalize()
        .unwrap()
}

#[test]
fn utf16_csharp_suppressions_share_decoded_source_without_rereading() {
    use crate::codebase::lang_frontends::source_text::read_frontend_source;
    use crate::diagnostics::InvocationObserver;

    let cases = [
        (
            "ComplexityFile.cs",
            "complexity",
            None,
            DisableDirective::File { line: 1 },
        ),
        (
            "ComplexityLines.cs",
            "complexity",
            Some(4),
            DisableDirective::NextLine { line: 3 },
        ),
        (
            "ComplexityLines.cs",
            "complexity",
            Some(6),
            DisableDirective::Line { line: 6 },
        ),
        (
            "DupFile.cs",
            "duplication",
            None,
            DisableDirective::File { line: 1 },
        ),
        (
            "DupLines.cs",
            "duplication",
            Some(4),
            DisableDirective::NextLine { line: 3 },
        ),
        (
            "DupLines.cs",
            "duplication",
            Some(13),
            DisableDirective::Line { line: 13 },
        ),
    ];
    for (twin, expected_decodes) in [("utf8", 0), ("utf16le", 1)] {
        let dir = fixture_dir(twin);
        for (name, rule, line, expected) in cases {
            let path = dir.join(name);
            let observer = InvocationObserver::new(true);
            let sources = SourceStore::new_observed(
                Arc::new(super::super::FileInventory::from_paths(
                    std::slice::from_ref(&path),
                )),
                Some(Arc::clone(&observer)),
            );
            let scored = read_frontend_source(&path, &sources).unwrap();
            let comments = sources.suppressions_for_path(&path).unwrap();
            let tokenized = read_frontend_source(&path, &sources).unwrap();
            assert!(Arc::ptr_eq(&scored, &tokenized), "{twin}/{name}");
            assert!(Arc::ptr_eq(&scored, &comments.source), "{twin}/{name}");
            assert_eq!(
                comments.matching(rule, line, true),
                Some(expected),
                "{twin}/{name}"
            );
            let work = observer.snapshot().work;
            assert_eq!(sources.physical_read_count(), 1, "{twin}/{name}");
            assert_eq!(
                work.get("source.reads").copied().unwrap_or(0),
                1,
                "{twin}/{name}"
            );
            assert_eq!(
                work.get("source.any_encoding_decodes")
                    .copied()
                    .unwrap_or(0),
                expected_decodes,
                "{twin}/{name}"
            );
        }
    }
}

#[test]
fn utf16_big_endian_csharp_suppressions_share_decoded_source_without_redecoding() {
    use crate::codebase::lang_frontends::source_text::read_frontend_source;
    use crate::diagnostics::InvocationObserver;

    let cases = [
        (
            "ComplexityFile.cs",
            "complexity",
            None,
            DisableDirective::File { line: 1 },
        ),
        (
            "ComplexityLines.cs",
            "complexity",
            Some(4),
            DisableDirective::NextLine { line: 3 },
        ),
        (
            "ComplexityLines.cs",
            "complexity",
            Some(6),
            DisableDirective::Line { line: 6 },
        ),
        (
            "DupFile.cs",
            "duplication",
            None,
            DisableDirective::File { line: 1 },
        ),
        (
            "DupLines.cs",
            "duplication",
            Some(4),
            DisableDirective::NextLine { line: 3 },
        ),
        (
            "DupLines.cs",
            "duplication",
            Some(13),
            DisableDirective::Line { line: 13 },
        ),
    ];
    let dir = fixture_dir("utf8");
    for (name, rule, line, expected) in cases {
        let path = dir.join(name);
        let text = std::fs::read_to_string(&path).unwrap();
        let mut bytes = vec![0xfe, 0xff];
        for unit in text.encode_utf16() {
            bytes.extend_from_slice(&unit.to_be_bytes());
        }
        let invalid = String::from_utf8(bytes).unwrap_err();
        let observer = InvocationObserver::new(true);
        let inventory = Arc::new(super::super::FileInventory::from_paths(
            std::slice::from_ref(&path),
        ));
        let id = inventory.id_for_normalized_path(&path).unwrap();
        let sources = SourceStore::new_observed(inventory, Some(Arc::clone(&observer)));
        sources.reads[id.index()]
            .set(Err(Arc::new(std::io::Error::new(
                std::io::ErrorKind::InvalidData,
                invalid,
            ))))
            .unwrap();

        let scored = read_frontend_source(&path, &sources).unwrap();
        let comments = sources.suppressions_for_path(&path).unwrap();
        let tokenized = read_frontend_source(&path, &sources).unwrap();
        let audited = sources.read_suppression_source_outcome(&path).unwrap();
        assert!(Arc::ptr_eq(&scored, &tokenized), "{name}");
        assert!(Arc::ptr_eq(&scored, &comments.source), "{name}");
        assert!(Arc::ptr_eq(&scored, &audited), "{name}");
        assert_eq!(
            comments.matching(rule, line, true),
            Some(expected),
            "{name}"
        );
        assert_eq!(sources.physical_read_count(), 0, "{name}");
        assert_eq!(
            observer
                .snapshot()
                .work
                .get("source.any_encoding_decodes")
                .copied()
                .unwrap_or(0),
            1,
            "{name}"
        );
    }
}

#[test]
fn any_encoding_path_handles_supplemental_missing_broken_and_non_csharp() {
    use crate::diagnostics::InvocationObserver;

    let supplemental = fixture_dir("utf16le").join("ComplexityFile.cs");
    let observer = InvocationObserver::new(true);
    let store = SourceStore::new_observed(
        Arc::new(super::super::FileInventory::from_paths(&[])),
        Some(Arc::clone(&observer)),
    );
    let first = store
        .read_suppression_source_outcome(&supplemental)
        .unwrap();
    let second = store.read_any_encoding_path(&supplemental).unwrap();
    assert!(Arc::ptr_eq(&first, &second));
    assert_eq!(store.physical_read_count(), 1);
    assert_eq!(
        observer
            .snapshot()
            .work
            .get("source.any_encoding_decodes")
            .copied()
            .unwrap_or(0),
        1
    );

    let missing = fixture_dir("utf16le").join("DoesNotExist.cs");
    assert!(store.read_any_encoding_path(&missing).is_err());
    assert!(store.suppressions_for_path(&missing).is_none());

    let broken = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/codebase-analysis/markdown-unread/fixture/docs/broken.md")
        .canonicalize()
        .unwrap();
    let broken_observer = InvocationObserver::new(true);
    let broken_store = SourceStore::new_observed(
        Arc::new(super::super::FileInventory::from_paths(
            std::slice::from_ref(&broken),
        )),
        Some(Arc::clone(&broken_observer)),
    );
    assert!(broken_store.read_any_encoding_path(&broken).is_err());
    assert!(broken_store.read_any_encoding_path(&broken).is_err());
    assert_eq!(broken_store.physical_read_count(), 1);
    assert_eq!(
        broken_observer
            .snapshot()
            .work
            .get("source.any_encoding_decodes")
            .copied()
            .unwrap_or(0),
        1
    );

    let non_cs = fixture_dir("utf8").join(".no-mistakes.yml");
    assert!(store.read_suppression_source_outcome(&non_cs).is_ok());
}
