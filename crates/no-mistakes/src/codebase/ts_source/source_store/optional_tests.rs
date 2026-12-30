use super::*;
use crate::codebase::lang_frontends::source_text::read_frontend_source;
use crate::codebase::ts_source::DisableDirective;
use crate::diagnostics::InvocationObserver;

const CASES: [(&str, &str, Option<u32>, DisableDirective); 6] = [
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

fn fixture_dir(twin: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/rules/complexity/fixture/utf16-disable")
        .join(twin)
        .canonicalize()
        .unwrap()
}

fn work_count(observer: &InvocationObserver, key: &str) -> u64 {
    observer.snapshot().work.get(key).copied().unwrap_or(0)
}

fn assert_shared_directive(
    label: &str,
    path: &Path,
    sources: &SourceStore,
    observer: &InvocationObserver,
    (rule, line, expected): (&str, Option<u32>, DisableDirective),
    (reads, decodes): (usize, u64),
) {
    let scored = read_frontend_source(path, sources).unwrap();
    let comments = sources.suppressions_for_path(path).unwrap();
    let tokenized = read_frontend_source(path, sources).unwrap();
    let audited = sources.read_suppression_source_outcome(path).unwrap();
    assert!(Arc::ptr_eq(&scored, &tokenized), "{label}");
    assert!(Arc::ptr_eq(&scored, comments.cached_source()), "{label}");
    assert!(Arc::ptr_eq(&scored, &audited), "{label}");
    assert_eq!(
        comments.matching(rule, line, true),
        Some(expected),
        "{label}"
    );
    assert_eq!(sources.physical_read_count(), reads, "{label}");
    assert_eq!(
        work_count(observer, "source.reads"),
        reads as u64,
        "{label}"
    );
    assert_eq!(
        work_count(observer, "source.any_encoding_decodes"),
        decodes,
        "{label}"
    );
}

#[test]
fn utf16_csharp_suppressions_share_decoded_source_without_rereading() {
    for (twin, decodes) in [("utf8", 0), ("utf16le", 1)] {
        let dir = fixture_dir(twin);
        for (name, rule, line, expected) in CASES {
            let path = dir.join(name);
            let observer = InvocationObserver::new(true);
            let sources = SourceStore::new_observed(
                Arc::new(super::super::FileInventory::from_paths(
                    std::slice::from_ref(&path),
                )),
                Some(Arc::clone(&observer)),
            );
            assert_shared_directive(
                &format!("{twin}/{name}"),
                &path,
                &sources,
                &observer,
                (rule, line, expected),
                (1, decodes),
            );
        }
    }
}

#[test]
fn utf16_big_endian_csharp_suppressions_share_decoded_source_without_redecoding() {
    let dir = fixture_dir("utf8");
    for (name, rule, line, expected) in CASES {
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
        assert_shared_directive(
            name,
            &path,
            &sources,
            &observer,
            (rule, line, expected),
            (0, 1),
        );
    }
}

#[test]
fn any_encoding_path_handles_supplemental_missing_broken_and_non_csharp() {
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
    assert_eq!(work_count(&observer, "source.any_encoding_decodes"), 1);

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
        work_count(&broken_observer, "source.any_encoding_decodes"),
        1
    );

    assert!(store
        .read_suppression_source_outcome(&fixture_dir("utf8").join(".no-mistakes.yml"))
        .is_ok());
}
