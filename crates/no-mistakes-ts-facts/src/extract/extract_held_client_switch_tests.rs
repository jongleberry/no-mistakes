use super::super::super::extract_held_client_tests::{covers_query, extract_held_client};
use super::locals;
use crate::ast::parse;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn switch_locals_cover_lexical_declarations_across_cases() {
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("sample.ts"),
        &allocator,
        "switch (0) { case 0: const first = 1; case 1: class Local {} function helper() {} var visible; }",
        SourceType::ts(),
    );
    let Statement::SwitchStatement(stmt) = parsed.program.body.first().unwrap() else {
        panic!("expected switch");
    };
    assert_eq!(locals(stmt), ["first", "Local", "helper"]);
}

#[test]
fn switch_cases_share_one_lexical_scope_until_switch_exit() {
    let source = r#"
async function switchFallthrough(pool: any, other: any) {
    const client = await pool.connect();
    var alias = client;
    switch (0) {
        case 0:
            const { alias } = other;
        case 1:
            alias.release();
            await pool.query("switch-shadowed");
            break;
    }
    client.release();
}


async function switchUnmodified(pool: any) {
    const client = await pool.connect();
    var alias = client;
    switch (0) {
        case 0:
            ;
        case 1:
            alias.release();
            await pool.query("switch-unmodified");
            break;
    }
    client.release();
}
"#;
    let facts = extract_held_client(source);
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"switch-shadowed\")"
    ));

    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"switch-unmodified\")"
    ));
}
