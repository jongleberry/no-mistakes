use super::{extract_import_facts_with_demands_and_forwarders, ExtractDemands};
use crate::ast::parse;
use crate::fx::FxHashSet;
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;
use std::sync::Arc;

pub(super) fn extract_held_client(source: &str) -> super::HeldClientFacts {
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

pub(super) fn covers_query(facts: &super::HeldClientFacts, source: &str, marker: &str) -> bool {
    let offset = source.find(marker).unwrap() as u32;
    facts
        .checkouts
        .iter()
        .any(|checkout| checkout.hold_start <= offset && offset < checkout.hold_end)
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
        ("standaloneDestructuring", true),
        ("standaloneLogical", true),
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

// Correlated-branch scenarios share one shape: aliases clear on opposite arms
// of a conditional on x, then a tail releases through them or breaks the
// correlation.
pub(super) fn branch_scenario(name: &str, tail: &str) -> String {
    format!(
        "async function {name}(pool, x) {{\n  const client = await pool.connect();\n  let a = client;\n  let b = client;\n  if (x) {{\n    a = null;\n  }} else {{\n    b = null;\n  }}\n  {tail}\n}}\n"
    )
}

pub(super) const BOTH_RELEASE: &str =
    "if (x) {\n    b.release();\n  } else {\n    a.release();\n  }\n  ";

pub(super) fn branch_scenarios(cases: &[(&str, &str)]) -> String {
    cases
        .iter()
        .map(|(name, tail)| branch_scenario(name, tail))
        .collect()
}

pub(super) fn check_branch_coverage(source: &str, expectations: &[(&str, bool, &str)]) {
    let facts = extract_held_client(source);
    for (marker, held, why) in expectations {
        assert_eq!(
            covers_query(&facts, source, marker),
            *held,
            "{why}: {:?}",
            facts.checkouts
        );
    }
}

#[test]
fn correlated_branch_aliases_release_through_surviving_alias() {
    let source = branch_scenarios(&[
        ("correlated", &format!("{BOTH_RELEASE}await pool.query(\"RELEASED\");")),
        ("leaking", "if (x) {\n    b.release();\n  }\n  await pool.query(\"LEAKED\");"),
        ("inverted", "if (!x) {\n    a.release();\n  } else {\n    b.release();\n  }\n  await pool.query(\"INVERTED\");"),
    ]);
    check_branch_coverage(
        &source,
        &[
            (
                "RELEASED",
                false,
                "both paths release through the surviving alias",
            ),
            ("LEAKED", true, "the negative path never releases"),
            (
                "INVERTED",
                false,
                "an inverted matching conditional still correlates",
            ),
        ],
    );
}
