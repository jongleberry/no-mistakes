use super::support::{fixtures, Database};
use pulldown_cmark::{Event, Options, Parser, TextMergeStream};

#[test]
fn postgres_catalog_cli_renders_markdown_snapshot() {
    let Some(database) = Database::create("markdown") else {
        return;
    };
    database.load(&fixtures().join("markdown/schema.sql"));
    let directory = tempfile::tempdir().unwrap();
    let output = directory.path().join("catalog.md");
    let run = |schema: &str, coverage: &str| {
        database.generate_with(
            schema,
            &[
                "--coverage",
                coverage,
                "--current-database",
                "catalog_demo",
                "--format",
                "markdown",
            ],
            &output,
        )
    };
    let complete = run("catalog_studio", "complete");
    assert!(
        complete.status.success(),
        "{}",
        String::from_utf8_lossy(&complete.stderr)
    );
    let rendered = std::fs::read_to_string(&output).unwrap();
    insta::assert_snapshot!("postgres_catalog_markdown", rendered);
    let events: Vec<_> =
        TextMergeStream::new(Parser::new_ext(&rendered, Options::ENABLE_TABLES)).collect();
    assert!(events
        .iter()
        .any(|event| matches!(event, Event::Code(name) if name.as_ref() == "finish|`")));
    assert!(events
        .iter()
        .any(|event| matches!(event, Event::Text(sql) if sql.as_ref() == r"'\|'::text")));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Text(sql) if sql.as_ref() == r"Escaped SQL 'line\nfeed'::text"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Code(labels) if labels.as_ref() == r"'matte', 'gloss|satin', 'line\nfeed', 'line\\nfeed'"
    )));
    assert!(events.iter().any(|event| matches!(
        event,
        Event::Code(key) if key.as_ref() == r"LIST (split_part(sample_path, '\'::text, 1))"
    )));
    assert!(!events
        .iter()
        .any(|event| matches!(event, Event::Html(_) | Event::InlineHtml(_))));

    assert!(!run("missing_catalog_studio", "complete").status.success());
    assert_eq!(std::fs::read_to_string(&output).unwrap(), rendered);
    assert!(run("catalog_studio", "ordering").status.success());
    let ordering = std::fs::read_to_string(&output).unwrap();
    assert!(ordering.contains("Coverage `ordering`"));
    assert!(ordering.contains("## Tables"));
    assert!(!ordering.contains("## Views"));
    assert_eq!(std::fs::read_dir(directory.path()).unwrap().count(), 1);
}
