use super::render;
use pulldown_cmark::{Event, Options, Parser, TextMergeStream};
use serde_json::json;

#[test]
fn renders_gfm_tables_code_spans_and_fenced_sql_without_html() {
    let catalog = json!({
        "schema": "catalog_studio",
        "currentDatabase": "catalog_demo",
        "coverage": "complete",
        "extensions": {
            "plpgsql": { "schema": "pg_catalog", "version": "1.0" }
        },
        "tables": {
            "\"tiles|`\"": {
                "relationKind": "table",
                "comment": "Tiles for the *sample* [display] <wall>.",
                "columns": {
                    "finish|`": {
                        "ordinalPosition": 1,
                        "dataType": "finish",
                        "nullable": false,
                        "defaultExpression": "'matte'::finish",
                        "comment": "Gloss | satin\n# finish note"
                    },
                    "label": {
                        "ordinalPosition": 2,
                        "dataType": "text",
                        "nullable": true,
                        "defaultExpression": "'\\|'::text",
                        "collation": "pg_catalog.\"C\""
                    },
                    "note": {
                        "ordinalPosition": 3,
                        "dataType": "text",
                        "nullable": true,
                        "defaultExpression": "'line\nfeed'::text"
                    }
                },
                "uniqueConstraints": {
                    "\"tiles|`_label_key\"": { "columns": ["label"] }
                }
            }
        },
        "enums": {
            "finish": { "values": ["matte", "gloss|satin", "line\nfeed", "line\\nfeed"] }
        },
        "functions": {
            "tile_note()": {
                "definition": "SELECT 'Kiln\n```\nnote';"
            }
        }
    });

    let rendered = render(&catalog).unwrap();
    assert!(rendered.contains("Tiles for the \\*sample\\* \\[display\\] \\<wall\\>."));
    assert!(rendered.contains("````sql\nSELECT 'Kiln\n```\nnote';\n````"));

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
    assert!(!events
        .iter()
        .any(|event| matches!(event, Event::Html(_) | Event::InlineHtml(_))));
}

#[test]
fn round_trips_block_markers_indentation_and_entities_as_literal_text() {
    let comments = [
        "- list item",
        "+ plus item",
        "1. ordered item",
        "2) paren item",
        "---",
        "===",
        "    indented code",
        "\ttabbed code",
        "entities &amp; &lt; &#35; stay literal",
    ];
    let mut tables = serde_json::Map::new();
    for (index, comment) in comments.iter().enumerate() {
        tables.insert(
            format!("t_{index}"),
            json!({
                "relationKind": "table",
                "comment": comment,
                "columns": {
                    "c": {
                        "ordinalPosition": 1,
                        "dataType": "text",
                        "nullable": true,
                        "comment": "cell &amp; &lt; &#35;"
                    }
                }
            }),
        );
    }
    let catalog = json!({
        "schema": "public",
        "currentDatabase": "demo",
        "coverage": "complete",
        "tables": tables
    });

    let rendered = render(&catalog).unwrap();
    let events: Vec<_> =
        TextMergeStream::new(Parser::new_ext(&rendered, Options::ENABLE_TABLES)).collect();
    assert!(!events.iter().any(|event| matches!(event, Event::Rule)));
    assert!(!events.iter().any(|event| matches!(
        event,
        Event::Start(pulldown_cmark::Tag::List(_) | pulldown_cmark::Tag::CodeBlock(_))
    )));
    for comment in comments {
        assert!(
            events
                .iter()
                .any(|event| matches!(event, Event::Text(text) if text.as_ref() == comment)),
            "expected literal comment {comment:?} in rendered markdown:\n{rendered}"
        );
    }
    assert!(events.iter().any(
        |event| matches!(event, Event::Text(text) if text.as_ref() == "cell &amp; &lt; &#35;")
    ));
}
