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
    assert_eq!(facts.checkouts.len(), 2);
    let before_offset = source.find("beforeRelease()").unwrap() as u32;
    let release_offset = source.find("await c1.release()").unwrap() as u32;
    assert!(facts.checkouts[0].hold_end > before_offset);
    assert!(facts.checkouts[0].hold_end <= release_offset);
    assert!(facts.awaited_calls.len() >= 10);
}
