use super::{extract_import_facts_with_demands_and_forwarders, ExtractDemands};
use crate::ast::parse;
use crate::fx::FxHashSet;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;
use std::sync::Arc;

fn extract_held_client(source: &str) -> super::HeldClientFacts {
    let allocator = Allocator::default();
    let parsed = parse(Path::new("sample.ts"), &allocator, source, SourceType::ts());
    let plan = ExtractDemands {
        value_flow: true,
        held_client_facts: true,
        ..Default::default()
    };
    extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        source,
        plan,
        Arc::new(FxHashSet::default()),
    )
    .value_flow
    .held_client
}

#[test]
fn held_client_helpers_cover_connect_release_and_awaited_call_shapes() {
    let source = r#"
async function validShapes(pool: any, cond: boolean, items: any[]) {
    // 1. try/catch/finally release (awaited release)
    const c1 = await pool.connect();
    try {
        await a();
    } catch (e) {
        await b();
    } finally {
        await beforeRelease();
        await c1.release();
    }

    // 2. straight-line release without try/finally
    const c2 = await pool.connect();
    await a();
    c2.release();

    // 3. early return/throw/break/continue stops straight-line release
    const c3 = await pool.connect();
    if (cond) {
        return;
    }
    throw new Error("boom");
    c3.release();
}

async function invalidConnectsAndReleases(pool: any) {
    const a1 = pool.connect();
    const a2 = await x;
    const a3 = await pool.connect?.();
    const a4 = await connect();
    const a5 = await pool?.connect();
    const a6 = await pool.query();
    const c = await pool.connect();
    const nope = 1;
    c.release?.();
    c?.release();
    c.close();
    release();
}

async function awaitedShapes(cond: boolean, items: any[]) {
    let x: any;
    await Promise.all([a(), b()]);
    await Promise.allSettled([a()]);
    await Promise.race([a()]);
    await Promise.any([a()]);
    await Promise.resolve(a());
    await Other.all([a()]);
    await Promise.all();
    await Promise.all(items);
    await (x, a());
    await (cond ? a() : b());
    await (a() || b());
    await (x = a());
    await 123;
    await (fn());
}
"#;

    let facts = extract_held_client(source);
    let before_offset = source.find("beforeRelease()").unwrap() as u32;
    let release_offset = source.find("await c1.release()").unwrap() as u32;
    let c1_spans: Vec<_> = facts
        .checkouts
        .iter()
        .filter(|checkout| checkout.client_names == ["c1"])
        .map(|checkout| (checkout.hold_start, checkout.hold_end))
        .collect();
    let c1 = facts
        .checkouts
        .iter()
        .find(|checkout| {
            checkout.client_names == ["c1"]
                && checkout.hold_start <= before_offset
                && checkout.hold_end > before_offset
        })
        .unwrap_or_else(|| panic!("c1 spans {c1_spans:?} miss {before_offset}"));
    assert!(c1.hold_end <= release_offset, "{c1_spans:?}");
    assert!(facts
        .checkouts
        .iter()
        .any(|checkout| checkout.client_names == ["c2"]));
    assert!(facts.checkouts.iter().all(|checkout| checkout
        .client_names
        .iter()
        .all(|name| matches!(name.as_str(), "c1" | "c2" | "c3" | "c"))));
    assert!(facts.awaited_calls.len() >= 10);
}

#[test]
fn mapper_cutoffs_keep_only_queries_that_can_run_before_suspension() {
    let path = crate::test_support::rule_fixture_root("postgres-held-client-imported-calls")
        .join("mapper-suspension/src/mapper.ts");
    let source = std::fs::read_to_string(path).unwrap();
    let facts = extract_held_client(&source);
    for (mapper, early) in [
        ("receiver", false),
        ("branches", false),
        ("beforeLeft", true),
        ("beforeRight", true),
        ("skipped", true),
        ("callee", false),
    ] {
        let start = source.find(&format!("function {mapper}(")).unwrap();
        let query = start + source[start..].find("pool.query").unwrap();
        let body = start + source[start..].find("await wrap").unwrap();
        let end = body + source[body..].find(';').unwrap();
        let cutoff = facts
            .first_suspension
            .values()
            .map(|&(_, offset)| offset as usize)
            .find(|offset| (body..=end).contains(offset))
            .unwrap();
        assert_eq!(query < cutoff, early, "{mapper}");
    }
}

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
        (&["c4", "a4", "copy4"][..], false),
        (&["c13", "a13", "copy13"][..], false),
    ] {
        assert_eq!(has(names), expected, "{names:?} in {:?}", facts.checkouts);
    }
}
