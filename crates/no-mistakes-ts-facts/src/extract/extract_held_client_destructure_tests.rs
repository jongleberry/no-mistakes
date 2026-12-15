use super::extract_held_client_destructure::binding_projections;
use super::extract_held_client_tests::extract_held_client;
use crate::ast::parse;
use oxc_allocator::Allocator;
use oxc_ast::ast::Statement;
use oxc_span::SourceType;
use std::path::Path;

#[test]
fn held_client_literal_destructuring_preserves_only_exact_alias_positions() {
    let source = r#"
async function declared(pool) { const c1 = await pool.connect(); const [a1] = [c1]; a1.release(); }
async function assigned(pool) { const c2 = await pool.connect(); let a2; [a2] = [c2]; a2.release(); }
async function replacement(pool, r) { const c3 = await pool.connect(); const [a3] = [r]; a3.release(); c3.release(); }
async function reordered(pool) { const c4 = await pool.connect(); let a4 = null, copy4; [a4, copy4] = [c4, a4]; copy4.release(); c4.release(); }
async function fallback(pool) { const c5 = await pool.connect(); const [a5 = c5] = [,]; a5.release(); }
async function uncertain(pool, maybe) { const c6 = await pool.connect(); const [a6 = c6] = [maybe]; a6.release(); c6.release(); }
async function nested(pool) { const c7 = await pool.connect(); const [[a7]] = [[c7]]; a7.release(); }
async function nestedReplacement(pool) { const c8 = await pool.connect(); const [[a8]] = [[[c8]]]; a8.release(); c8.release(); }
async function spreadPrefix(pool, others) { const c9 = await pool.connect(); const [a9, ...rest9] = [c9, ...others]; a9.release(); }
async function spreadUnknown(pool, others) { const c10 = await pool.connect(); const [a10] = [...others]; a10.release(); c10.release(); }
async function assignedFallback(pool) { const c11 = await pool.connect(); let a11; [a11 = c11] = []; a11.release(); }
async function destructuredCheckout(pool) { const [c12] = [await pool.connect()]; c12.release(); }
async function defaultAfterWrite(pool) { const c13 = await pool.connect(); let a13 = null, copy13; [a13, copy13 = a13] = [c13,]; copy13.release(); c13.release(); }
async function assignmentShapes(pool, other, obj, items) {
  const c14 = await pool.connect();
  let x, y, z, rest;
  [x] = other;
  [x, y, z] = [...other, x];
  [x, ...rest] = [x];
  ({ x } = obj);
  obj.x = x;
  [x = x] = [x];
  x += 1;
  for (const item of items) {}
  c14.release();
}
async function declarationShapes(pool, other, obj) {
  const c15 = await pool.connect();
  const [d15] = other;
  const [[n15]] = [];
  const { p15 } = obj;
  const [s15, t15] = [...other, c15];
  c15.release();
}
async function replacementWrite(pool, replacement) {
  const c16 = await pool.connect();
  const a16 = c16;
  a16 = replacement;
  a16.release();
  c16.release();
}
async function nestedDeclarationWrite(pool, replacement) {
  const c17 = await pool.connect();
  const [, [a17, missing17]] = [(c17 = replacement), [c17]];
  a17.release();
  c17.release();
}
async function nestedAssignmentWrite(pool, replacement) {
  const c18 = await pool.connect();
  let a18;
  [, [a18, missing18]] = [(c18 = replacement), [c18]];
  a18.release();
  c18.release();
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
    for (names, expected) in [
        (&["c1", "a1"][..], true),
        (&["c2", "a2"][..], true),
        (&["c3"][..], true),
        (&["c4", "a4"][..], true),
        (&["c5", "a5"][..], true),
        (&["c6"][..], true),
        (&["c7", "a7"][..], true),
        (&["c8"][..], true),
        (&["c9", "a9"][..], true),
        (&["c10"][..], true),
        (&["c11", "a11"][..], true),
        (&["c12"][..], true),
        (&["c13", "a13"][..], true),
        (&["c14"][..], true),
        (&["c15"][..], true),
        (&["c16"][..], true),
        (&["c17"][..], true),
        (&["c18"][..], true),
        (&["c17", "a17"][..], false),
        (&["c18", "a18"][..], false),
        (&["c4", "a4", "copy4"][..], false),
        (&["c13", "a13", "copy13"][..], false),
    ] {
        assert_eq!(has(names), expected, "{names:?} in {:?}", facts.checkouts);
    }
}

#[test]
fn literal_array_projection_marks_only_exact_sources_directly() {
    let source = "const [exact, missing = fallback, later, ...rest] = [client, , ...others];";
    let allocator = Allocator::default();
    let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
    let Statement::VariableDeclaration(declaration) = &parsed.program.body[0] else {
        panic!("expected declaration");
    };
    let declarator = &declaration.declarations[0];
    let projections = binding_projections(&declarator.id, declarator.init.as_ref().unwrap());
    let rows: Vec<_> = projections
        .iter()
        .map(|projection| (projection.name.as_str(), projection.init.is_some()))
        .collect();
    assert_eq!(
        rows,
        [
            ("exact", true),
            ("missing", true),
            ("later", false),
            ("rest", false),
        ]
    );
}

#[test]
fn destructured_checkout_covers_later_rhs_evaluation() {
    let source = r#"
async function declarationQuery(pool) {
  const [c17, rows17] = [await pool.connect(), await pool.query("DECL")];
  c17.release();
  return rows17;
}
async function assignmentQuery(pool) {
  let c18;
  let rows18;
  [c18, rows18] = [await pool.connect(), await pool.query("ASSIGN")];
  c18.release();
  return rows18;
}
async function queryBefore(pool) {
  const [rows19, c19] = [await pool.query("BEFORE"), await pool.connect()];
  c19.release();
  return rows19;
}
"#;
    let facts = extract_held_client(source);
    let covers = |name, marker| {
        let offset = source.find(marker).unwrap() as u32;
        facts.checkouts.iter().any(|checkout| {
            checkout.client_names.iter().any(|held| held == name)
                && checkout.hold_start <= offset
                && checkout.hold_end > offset
        })
    };
    assert!(covers("c17", "DECL"), "{:?}", facts.checkouts);
    assert!(covers("c18", "ASSIGN"), "{:?}", facts.checkouts);
    assert!(!covers("c19", "BEFORE"), "{:?}", facts.checkouts);
}
