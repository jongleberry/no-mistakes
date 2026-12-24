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
