use super::super::extract_held_client_tests::{covers_query, extract_held_client};
use super::loop_body;
use crate::ast::parse;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn loop_body_returns_a_loop_body() {
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("sample.ts"),
        &allocator,
        "while (true) { break; }",
        SourceType::ts(),
    );
    let stmt = parsed.program.body.first().unwrap();
    assert!(matches!(
        loop_body(stmt),
        Some(Statement::BlockStatement(_))
    ));
}

#[test]
fn loop_tests_use_updated_holds_and_assignments() {
    let source = r#"
async function repeatedTest(pool: any) {
    let client: any;
    for (; (await pool.query("repeated-test")).rowCount; client = await pool.connect()) {
        if (client) {
            client.release();
            break;
        }
    }
}

async function testAssignment(pool: any, other: any) {
    const client = await pool.connect();
    var alias = client;
    for (; (alias = other);) {
        alias.release();
        await pool.query("test-assignment");
        break;
    }
    client.release();
}

async function updateRelease(pool: any) {
    for (const client = await pool.connect(); more(); (client.release(), await pool.query("update-release"))) {
    }
}
"#;
    let facts = extract_held_client(source);
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"repeated-test\")"
    ));
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"test-assignment\")"
    ));
    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"update-release\")"
    ));
}

#[test]
fn loop_expression_prefixes_shape_throw_states() {
    let source = r#"
async function initSequence(pool: any) {
    let client: any;
    try {
        for (client = await pool.connect(), validate();;) {
            client.release();
            break;
        }
    } catch {
        await pool.query("init-sequence-throw");
    }
}

async function updateSequence(pool: any) {
    let client: any;
    try {
        for (let i = 0; i < 2; (client = await pool.connect(), validate())) {
            i += 1;
            continue;
        }
    } catch {
        await pool.query("update-sequence-throw");
    }
}

async function multipleDeclarators(pool: any) {
    try {
        for (const client = await pool.connect(), unused = fail();;) {
            client.release();
            break;
        }
    } catch {
        await pool.query("multiple-declarator-throw");
    }
}

async function breakSkipsUpdate(pool: any) {
    let client: any;
    try {
        for (let i = 0; i < 2; (client = await pool.connect(), validate())) {
            break;
        }
    } catch {
        await pool.query("break-skips-update");
    }
}

async function loopRelease(pool: any) {
    let client: any;
    try {
        for (client = await pool.connect(), client.release();;) {
            break;
        }
    } catch {
        await pool.query("loop-release-quiet");
    }
}

async function loopReleaseArgumentsThrow(pool: any) {
    let client: any;
    try {
        for (client = await pool.connect(), client.release(fail());;) {
            break;
        }
    } catch {
        await pool.query("loop-release-arguments-throw");
    }
}
"#;
    let facts = extract_held_client(source);
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"init-sequence-throw\")"
    ));
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"update-sequence-throw\")"
    ));
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"multiple-declarator-throw\")"
    ));
    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"break-skips-update\")"
    ));
    assert!(!covers_query(
        &facts,
        source,
        "pool.query(\"loop-release-quiet\")"
    ));
    assert!(covers_query(
        &facts,
        source,
        "pool.query(\"loop-release-arguments-throw\")"
    ));
}

#[test]
fn loop_replay_accounts_for_invalidated_conditional_aliases() {
    use super::super::extract_held_client_tests::{branch_scenarios, check_branch_coverage};
    let source = branch_scenarios(&[(
        "loopReplay",
        "for (;;) {\n    if (stop) {\n      if (x) {\n        b.release();\n      } else {\n        a.release();\n      }\n      break;\n    }\n    x = !x;\n    stop = true;\n  }\n  await pool.query(\"REPLAY\");",
    )]);
    check_branch_coverage(
        &source,
        &[(
            "REPLAY",
            true,
            "the replayed iteration invalidates the correlation",
        )],
    );
}
