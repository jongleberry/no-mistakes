use super::super::extract_held_client_tests::{covers_query, extract_held_client};
use super::{may_throw, statement_locals};
use crate::ast::parse;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn statement_locals_cover_lexical_declarations() {
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("sample.ts"),
        &allocator,
        "let client = connect(); class Local {} function helper() {} var visible;",
        SourceType::ts(),
    );
    assert_eq!(
        statement_locals(&parsed.program.body),
        ["client", "Local", "helper"]
    );
    assert!(may_throw(&parsed.program.body[0]));
}

#[test]
fn completed_declarators_shape_throw_states() {
    let source = r#"
async function declaratorThrow(pool: any, other: any) {
    const client = await pool.connect();
    var alias = client;
    try {
        var alias = other, unused = fail();
    } catch {
        alias.release();
        await pool.query("declarator-throw");
    }
    client.release();
}

async function declaratorUnmodified(pool: any) {
    const client = await pool.connect();
    var alias = client;
    try {
        var unused = fail();
    } catch {
        alias.release();
        await pool.query("declarator-unmodified");
    }
    client.release();
}

async function declaratorLiteral(pool: any) {
    try {
        const held = await pool.connect(), retries = 0;
        held.release();
    } catch {
        await pool.query("declarator-literal");
    }
}
"#;
    let facts = extract_held_client(source);
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"declarator-throw\")"
    ));
    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"declarator-unmodified\")"
    ));
    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"declarator-literal\")"
    ));
}
