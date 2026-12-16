use super::extract_held_client_tests::{covers_query, extract_held_client};

#[test]
fn write_visitor_collects_update_writes_and_stops_at_nested_functions() {
    use crate::ast::parse;
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, Statement};
    use oxc_span::SourceType;
    use std::path::Path;

    let source = "const values = [client++, () => (client = replacement), function () { client = replacement; }];";
    let allocator = Allocator::default();
    let parsed = parse(Path::new("writes.ts"), &allocator, source, SourceType::ts());
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected a variable declaration")
    };
    let Some(Expression::ArrayExpression(array)) = &declaration.declarations[0].init else {
        panic!("expected an array initializer")
    };
    let writes = |index: usize| {
        super::extract_held_client_destructure_writes::written_identifiers(
            array.elements[index].as_expression().unwrap(),
        )
    };
    assert_eq!(writes(0), vec!["client".to_string()]);
    assert!(writes(1).is_empty());
    assert!(writes(2).is_empty());
}

#[test]
fn immediately_invoked_function_writes_count() {
    use crate::ast::parse;
    use oxc_allocator::Allocator;
    use oxc_ast::ast::{Expression, Statement};
    use oxc_span::SourceType;
    use std::path::Path;

    let source = "const values = [(() => (client = replacement))(), (function () { client = replacement; })()];";
    let allocator = Allocator::default();
    let parsed = parse(Path::new("writes.ts"), &allocator, source, SourceType::ts());
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected a variable declaration")
    };
    let Some(Expression::ArrayExpression(array)) = &declaration.declarations[0].init else {
        panic!("expected an array initializer")
    };
    for index in 0..2 {
        assert_eq!(
            super::extract_held_client_destructure_writes::written_identifiers(
                array.elements[index].as_expression().unwrap(),
            ),
            vec!["client".to_string()]
        );
    }
}

#[test]
fn explicit_undefined_runs_destructuring_defaults() {
    let source = r#"
async function declaredUndefined(pool) {
  const c20 = await pool.connect();
  const [a20 = c20] = [void 0];
  a20.release();
}
async function assignedUndefined(pool) {
  const c21 = await pool.connect();
  let a21;
  [a21 = c21] = [void 0];
  a21.release();
}
"#;
    let facts = extract_held_client(source);
    let has = |names: &[&str]| {
        facts.checkouts.iter().any(|checkout| {
            checkout
                .client_names
                .iter()
                .map(String::as_str)
                .eq(names.iter().copied())
        })
    };
    assert!(has(&["c20", "a20"]), "{:?}", facts.checkouts);
    assert!(has(&["c21", "a21"]), "{:?}", facts.checkouts);
}

#[test]
fn destructuring_write_order_keeps_replaced_checkouts_open() {
    let source = r#"
async function repeatedTarget(pool, replacement) {
  let client;
  [client, client] = [await pool.connect(), replacement];
  client.release();
  await pool.query("REPEATED_TARGET");
}
async function rhsWrite(pool, replacement) {
  let client = await pool.connect();
  const [, alias] = [(client = replacement), client];
  alias.release();
  await pool.query("RHS_WRITE");
}
async function defaultAfterRhsWrite(pool, replacement) {
  let client = await pool.connect();
  const [alias = client] = [void 0, client = replacement];
  alias.release();
  await pool.query("DEFAULT_RHS_WRITE");
}
async function capturedOldValue(pool, auditPool) {
  let client = await auditPool.connect();
  let alias;
  [client, alias] = [await pool.connect(), client];
  alias.release();
  await pool.query("CAPTURED_OLD_VALUE");
  client.release();
}
async function skippedUncertainValue(pool) {
  let n = 0;
  const [,, client] = [(n = 1), n, await pool.connect()];
  await pool.query("SKIPPED_UNCERTAIN_VALUE");
  client.release();
}
async function earlierDefaultWrite(pool, replacement) {
  let client = await pool.connect();
  const [unused = (client = replacement), alias = client] = [void 0, void 0];
  alias.release();
  await pool.query("EARLIER_DEFAULT_WRITE");
}
async function assignedEarlierDefaultWrite(pool, replacement) {
  let client = await pool.connect();
  let unused;
  let alias;
  [unused = (client = replacement), alias = client] = [void 0, void 0];
  alias.release();
  await pool.query("ASSIGNED_EARLIER_DEFAULT_WRITE");
}
"#;
    let facts = extract_held_client(source);
    let covers = |marker| covers_query(&facts, source, marker);
    assert!(covers("REPEATED_TARGET"), "{:?}", facts.checkouts);
    assert!(covers("RHS_WRITE"), "{:?}", facts.checkouts);
    assert!(covers("DEFAULT_RHS_WRITE"), "{:?}", facts.checkouts);
    assert!(covers("CAPTURED_OLD_VALUE"), "{:?}", facts.checkouts);
    assert!(covers("SKIPPED_UNCERTAIN_VALUE"), "{:?}", facts.checkouts);
    assert!(covers("EARLIER_DEFAULT_WRITE"), "{:?}", facts.checkouts);
    assert!(
        covers("ASSIGNED_EARLIER_DEFAULT_WRITE"),
        "{:?}",
        facts.checkouts
    );
}

#[test]
fn update_writes_count_but_nested_function_writes_do_not() {
    let source = r#"
async function updateWrite(pool) {
  let client = await pool.connect();
  const [, alias] = [client++, client];
  alias.release();
  await pool.query("UPDATE_WRITE");
}
async function arrowWriteIsNotRun(pool, replacement) {
  let client = await pool.connect();
  const [, alias] = [() => (client = replacement), client];
  alias.release();
  await pool.query("ARROW_WRITE");
}
async function functionWriteIsNotRun(pool, replacement) {
  let client = await pool.connect();
  const [, alias] = [function () { client = replacement; }, client];
  alias.release();
  await pool.query("FUNCTION_WRITE");
}
"#;
    let facts = extract_held_client(source);
    let covers = |marker| covers_query(&facts, source, marker);
    assert!(covers("UPDATE_WRITE"), "{:?}", facts.checkouts);
    assert!(!covers("ARROW_WRITE"), "{:?}", facts.checkouts);
    assert!(!covers("FUNCTION_WRITE"), "{:?}", facts.checkouts);
}

#[test]
fn ordered_initializers_keep_only_reachable_holds() {
    let nested = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/ordered-initializers/src/nested.ts");
    let sequence = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/ordered-initializers/src/sequence.ts");
    for (source, held, released) in [
        (
            nested,
            ["nested declaration", "nested assignment", "local write"],
            "captured before write",
        ),
        (
            sequence,
            ["loop throw", "ordinary throw", "separate throw"],
            "already released",
        ),
    ] {
        let facts = extract_held_client(source);
        for marker in held {
            assert!(covers_query(&facts, source, marker), "{marker}");
        }
        assert!(!covers_query(&facts, source, released), "{released}");
    }
}
