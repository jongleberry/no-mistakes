use super::common::{file_paths, fixture, has_path_with_via, run_json};

#[test]
fn dart_http_edges_survive_a_latin1_byte() {
    let root = fixture("dart-latin1-http");
    for caller in ["lib/utf8_api.dart", "lib/latin1_api.dart"] {
        let report = run_json(&root, &["dependencies", caller]);
        assert!(
            has_path_with_via(&report, "backend/src/server.ts", "http"),
            "{caller}: {report}"
        );
    }
}

#[test]
fn markdown_links_survive_other_encodings() {
    let report = run_json(
        &fixture("markdown-latin1"),
        &["dependents", "docs/setup.md"],
    );
    assert_eq!(
        file_paths(&report),
        [
            "docs/latin1.md",
            "docs/latin1.mdx",
            "docs/utf16.md",
            "docs/utf8.md",
            "docs/utf8.mdx",
        ],
        "{report}"
    );
}

#[test]
fn kafka_edges_survive_other_encodings() {
    let root = fixture("kafka-latin1");
    for consumer in [
        "java/Utf8Consumer.java",
        "java/Latin1Consumer.java",
        "csharp/Utf8Consumer.cs",
        "csharp/Utf16Consumer.cs",
    ] {
        let report = run_json(
            &root,
            &[
                "dependents",
                consumer,
                "--relationship",
                "queue",
                "--depth",
                "2",
            ],
        );
        let producers = file_paths(&report);
        for producer in [
            "java/Utf8Producer.java",
            "java/Latin1Producer.java",
            "php/latin1_producer.php",
            "csharp/Utf8Producer.cs",
            "csharp/Utf16Producer.cs",
        ] {
            assert!(
                producers.iter().any(|path| path == producer),
                "{consumer} <- {producer}: {report}"
            );
        }
    }
}

const UNREAD_PAGE: &str = "cannot read this Markdown page, so its links are missing: it starts as UTF-16 but is not valid UTF-16";

fn unread_pages(report: &serde_json::Value) -> Vec<&str> {
    report["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .map(|diagnostic| {
            assert_eq!(diagnostic["kind"], "unreadable-markdown", "{report}");
            assert_eq!(diagnostic["detail"], UNREAD_PAGE, "{report}");
            diagnostic["file"].as_str().unwrap()
        })
        .collect()
}

#[test]
fn dependents_name_a_page_whose_links_are_unknown() {
    let root = fixture("markdown-unread");
    let report = run_json(&root, &["dependents", "docs/setup.md"]);
    assert_eq!(
        file_paths(&report),
        ["docs/guide.md", "src/guide.test.ts"],
        "{report}"
    );
    assert_eq!(unread_pages(&report), ["docs/broken.md"]);

    let imports = run_json(
        &root,
        &["dependents", "docs/setup.md", "--relationship", "import"],
    );
    assert!(unread_pages(&imports).is_empty(), "{imports}");
}

#[test]
fn dependencies_name_an_unread_page_only_where_its_links_are_missing() {
    let root = fixture("markdown-unread");
    for (args, expected) in [
        (
            &["dependencies", "docs/broken.md"][..],
            &["docs/broken.md"][..],
        ),
        (&["dependencies", "docs/index.md"], &["docs/broken.md"]),
        (
            &["dependencies", "docs/index.md", "--filter", "src/**"],
            &["docs/broken.md"],
        ),
        (&["dependencies", "docs/index.md", "--depth", "1"], &[]),
        (&["dependencies", "docs/guide.md"], &[]),
    ] {
        let report = run_json(&root, args);
        assert_eq!(unread_pages(&report), expected, "{args:?}: {report}");
    }
}

#[test]
fn an_unread_page_is_a_warning_on_stderr() {
    let root = fixture("markdown-unread");
    let output =
        super::common::run_in(&root, &["dependents", "docs/setup.md", "--format", "paths"]);
    super::common::assert_success(&output);
    assert_eq!(
        super::common::stdout(&output),
        "docs/guide.md\nsrc/guide.test.ts\n"
    );
    assert_eq!(
        String::from_utf8_lossy(&output.stderr).trim_end(),
        format!("warning: docs/broken.md: {UNREAD_PAGE}")
    );
}
