use super::same_hold;
use crate::ast::parse;
use crate::extract::extract_held_client_hold::Hold;
use crate::extract::{
    extract_import_facts_with_demands_and_forwarders, ExtractDemands, HeldClientCheckout,
};
use oxc_allocator::Allocator;
use oxc_span::SourceType;
use std::path::Path;
use std::sync::Arc;

fn extract_factory_checkouts(source: &str, groups: &[&[&str]]) -> Vec<HeldClientCheckout> {
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("fixture.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    let factory_end_groups: Arc<[Arc<[String]>]> = groups
        .iter()
        .map(|g| Arc::<[String]>::from(g.iter().map(|s| (*s).to_owned()).collect::<Vec<_>>()))
        .collect();
    let demands = ExtractDemands {
        value_flow: true,
        identifier_provenance: true,
        held_client_facts: true,
        factory_end_groups,
        ..Default::default()
    };
    let facts = extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        source,
        demands,
        Default::default(),
    );
    facts.value_flow.held_client.checkouts
}

#[test]
fn factory_holds_handle_computed_end_methods_disposers_sequences_and_yield() {
    let source = r#"
export async function* flow(url: string) {
  const tx1 = await beginTransaction();
  await tx1["commit"]();
  await fetch(url);

  const tx2 = await beginTransaction();
  const done = await tx2.commit();
  await fetch(url);

  const tx3 = await beginTransaction();
  (await tx3.rollback(), await fetch(url));

  const tx4 = await beginTransaction();
  yield await tx4.commit();
  await fetch(url);

  const tx5 = await beginTransaction();
  await tx5[Symbol.asyncDispose]();
  await fetch(url);

  const tx6 = await beginTransaction();
  tx6[Symbol.dispose]();
  await fetch(url);

  const tx7 = await beginTransaction();
  await tx7.commit(await fetch(url));
  await fetch(url);

  {
    await using tx8 = await beginTransaction();
    await tx8("SELECT 1");
  }
  await fetch(url);

  const nonAwait = beginTransaction();
  const awaitedNonCall = await nonAwait;
  yield;
  await other.commit();
  const ignored = await other.commit();
  await getTx().commit();
  await getTx()["commit"]();
  await tx8[Symbol.iterator]();
  await tx8[key]();
  await tx8.commit?.();
  try {
    const tx9 = await beginTransaction();
    const tx10 = await beginTransaction();
    await tx9.commit();
    await tx10.commit();
  } catch {}
  void awaitedNonCall;
  void ignored;
}
"#;
    let checkouts = extract_factory_checkouts(source, &[&["commit", "rollback"]]);
    assert!(checkouts.len() >= 7, "expected checkouts: {checkouts:?}");
    let arg_fetch = source.find("tx7.commit(await fetch").unwrap() as u32 + 11;
    assert!(
        checkouts
            .iter()
            .any(|c| c.client_names.contains(&"tx7".to_owned())
                && arg_fetch >= c.hold_start
                && arg_fetch < c.hold_end),
        "argument fetch inside commit() must stay covered"
    );
    let after_block = source.rfind("await fetch(url);").unwrap() as u32;
    assert!(
        !checkouts
            .iter()
            .any(|c| c.client_names.contains(&"tx8".to_owned())
                && after_block >= c.hold_start
                && after_block < c.hold_end),
        "await using must end at block exit"
    );
    let pool_hold = Hold::pool("c", 10, 20, 30);
    let mut factory_hold = Hold::pool("c", 10, 20, 30);
    factory_hold.factory_end_methods = Some(Arc::from(["commit".to_owned()]));
    assert!(same_hold(&pool_hold, &Hold::pool("c", 10, 20, 40)));
    assert!(!same_hold(&pool_hold, &factory_hold));
}

#[test]
fn returned_expr_detachment_covers_spread_assign_chain_and_nested_scopes() {
    let source = r#"
export function forms(u: string, c: any, list: any[]) {
  let saved: unknown;
  const f1 = () => Promise.all([...getList(u), fetch(u)], extra(u));
  const f2 = () => Promise.all(list);
  const f3 = () => (saved = fetch(u));
  const f4 = () => c?.send(u);
  const f5 = () => c?.value;
  const f6 = () => ({ fn: function () { return fetch(u); }, cls: class { m() { return fetch(u); } }, p: fetch(u) });
  return [f1, f2, f3, f4, f5, f6, saved];
}
"#;
    let allocator = Allocator::default();
    let parsed = parse(
        Path::new("fixture.ts"),
        &allocator,
        source,
        SourceType::ts(),
    );
    let demands = ExtractDemands {
        value_flow: true,
        identifier_provenance: true,
        held_client_facts: true,
        ..Default::default()
    };
    let facts = extract_import_facts_with_demands_and_forwarders(
        &parsed.program,
        source,
        demands,
        Default::default(),
    );
    let detached = &facts.value_flow.held_client.detached_results;
    assert!(detached.contains(&(source.find("getList(u)").unwrap() as u32)));
    assert!(detached.contains(&(source.find("extra(u)").unwrap() as u32)));
    assert!(detached.contains(&(source.rfind("fetch(u)").unwrap() as u32)));
    assert!(!detached.contains(&(source.find("fetch(u)],").unwrap() as u32)));
    assert!(!detached.contains(&(source.find("c?.send(u)").unwrap() as u32)));
}

#[test]
fn factory_end_promise_chains_require_await_and_non_optional_links() {
    let source = r#"
export async function chains(url: string, noop: () => void, a: () => void, b: () => void) {
  const tx1 = await beginTransaction();
  await tx1.rollback().catch(noop);
  await fetch(url);
  const tx2 = await beginTransaction();
  await tx2.commit().then(a)["finally"](b);
  await fetch(url);
  const tx3 = await beginTransaction();
  tx3.rollback().catch(noop);
  await fetch(url);
  const tx4 = await beginTransaction();
  await tx4.commit()?.catch(noop);
  await fetch(url);
  const tx5 = await beginTransaction();
  await tx5.commit().other(noop);
  await fetch(url);
  const tx6 = await beginTransaction();
  await tx6.commit()[0](noop);
  await fetch(url);
}
"#;
    let checkouts = extract_factory_checkouts(source, &[&["commit", "rollback"]]);
    let fetches: Vec<u32> = source
        .match_indices("await fetch(url);")
        .map(|(i, _)| i as u32)
        .collect();
    assert_eq!(fetches.len(), 6);
    let holds_at = |name: &str, pos: u32| {
        checkouts.iter().any(|c| {
            c.client_names.iter().any(|n| n == name) && pos >= c.hold_start && pos < c.hold_end
        })
    };
    assert!(!holds_at("tx1", fetches[0]), "awaited .catch ends hold");
    assert!(
        !holds_at("tx2", fetches[1]),
        "awaited .then['finally'] ends hold"
    );
    assert!(holds_at("tx3", fetches[2]), "unawaited chain stays held");
    assert!(
        holds_at("tx4", fetches[3]),
        "optional chain link stays held"
    );
    assert!(holds_at("tx5", fetches[4]), "non-promise method stays held");
    assert!(
        holds_at("tx6", fetches[5]),
        "non-string computed link stays held"
    );
}
