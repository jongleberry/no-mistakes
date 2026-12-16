use super::extract_held_client_promise_join::suspension_while_held;
use super::extract_held_client_tests::extract_held_client;

fn schedule_call(source: &str, fn_name: &str) -> (u32, u32) {
    let start = source
        .find(&format!("function {fn_name}("))
        .or_else(|| source.find(&format!("function* {fn_name}(")))
        .unwrap_or_else(|| panic!("missing {fn_name}"));
    let rel = source[start..]
        .find("schedule()")
        .unwrap_or_else(|| panic!("{fn_name} does not call schedule()"));
    let at = (start + rel) as u32;
    (at, at + "schedule()".len() as u32)
}

fn awaits_schedule(source: &str, fn_name: &str) -> bool {
    extract_held_client(source)
        .awaited_calls
        .contains(&schedule_call(source, fn_name))
}

#[test]
fn saved_promise_joined_before_release_is_awaited() {
    let source = r#"
async function joinedLater(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    await pending;
    client.release();
}
async function schedule() {
    return Promise.resolve().then(() => pool.query("select 1"));
}
"#;
    assert!(awaits_schedule(source, "joinedLater"));
}

#[test]
fn saved_promise_joined_only_after_synchronous_release_is_not_awaited() {
    let source = r#"
async function releasedFirst(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    client.release();
    await pending;
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(!awaits_schedule(source, "releasedFirst"));
}

#[test]
fn bare_call_released_without_suspension_is_not_awaited() {
    let source = r#"
async function detached(pool: any) {
    const client = await pool.connect();
    schedule();
    client.release();
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(!awaits_schedule(source, "detached"));
}

#[test]
fn intervening_suspension_joins_a_saved_promise_before_release() {
    let source = r#"
async function suspended(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    await other();
    client.release();
    await pending;
}
async function other() {}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(awaits_schedule(source, "suspended"));
}

#[test]
fn one_branch_joining_before_release_keeps_the_call_awaited() {
    let source = r#"
async function branchJoins(pool: any, cond: boolean) {
    const client = await pool.connect();
    const pending = schedule();
    if (cond) {
        await pending;
        client.release();
    } else {
        client.release();
    }
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(awaits_schedule(source, "branchJoins"));
}

#[test]
fn every_branch_releasing_before_the_join_is_not_awaited() {
    let source = r#"
async function branchReleases(pool: any, cond: boolean) {
    const client = await pool.connect();
    const pending = schedule();
    if (cond) {
        client.release();
    } else {
        client.release();
    }
    await pending;
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(!awaits_schedule(source, "branchReleases"));
}

#[test]
fn uncertain_conditional_join_stays_awaited() {
    let source = r#"
async function opaque(pool: any, cond: boolean) {
    const client = await pool.connect();
    const pending = schedule();
    await (cond ? pending : other());
    client.release();
}
async function other() {}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(awaits_schedule(source, "opaque"));
}

#[test]
fn alias_joined_during_the_hold_is_awaited_and_after_release_is_not() {
    let during = r#"
async function aliasDuring(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    const alias = pending;
    await alias;
    client.release();
}
async function schedule() { return Promise.resolve(); }
"#;
    let after = r#"
async function aliasAfter(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    const alias = pending;
    client.release();
    await alias;
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(awaits_schedule(during, "aliasDuring"));
    assert!(!awaits_schedule(after, "aliasAfter"));
}

#[test]
fn nested_callback_await_does_not_join_before_a_synchronous_release() {
    let source = r#"
async function nested(pool: any) {
    const client = await pool.connect();
    const pending = schedule();
    const run = async () => {
        await pending;
    };
    client.release();
    return run;
}
async function schedule() { return Promise.resolve(); }
"#;
    assert!(!awaits_schedule(source, "nested"));
}

#[test]
fn suspension_without_a_checkout_is_not_a_join() {
    assert!(!suspension_while_held(
        10,
        None,
        &[],
        std::iter::once(20),
        &Default::default(),
        |_, _, _| unreachable!()
    ));
}

#[test]
fn release_operands_suspend_only_after_argument_evaluation() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/release-operands/src/example.ts");
    assert!(!awaits_schedule(source, "released"));
    assert!(!awaits_schedule(source, "iterated"));
    assert!(!awaits_schedule(source, "yielded"));
    assert!(awaits_schedule(source, "stillHeld"));
}

#[test]
fn loop_joins_require_a_checkout_carried_to_the_next_iteration() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/later-iterations/src/example.ts");
    assert!(awaits_schedule(source, "repeated"));
    assert!(awaits_schedule(source, "yielded"));
    assert!(awaits_schedule(source, "iterated"));
    assert!(!awaits_schedule(source, "released"));
    assert!(awaits_schedule(source, "acquiredInside"));
    assert!(!awaits_schedule(source, "exitReleased"));
    assert!(awaits_schedule(source, "acquiredInUpdate"));
    assert!(!awaits_schedule(source, "releasedInUpdate"));
}

#[test]
fn update_suspension_joins_only_before_releasing_the_original_checkout() {
    let source = include_str!("../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/replacement-update/src/example.ts");
    assert!(!awaits_schedule(source, "releasedFirst"));
    assert!(awaits_schedule(source, "suspendedFirst"));
}
