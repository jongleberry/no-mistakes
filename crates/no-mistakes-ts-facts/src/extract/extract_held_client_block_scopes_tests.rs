use super::extract_held_client_tests::extract_held_client;

#[test]
fn held_client_scopes_distinguish_shadowed_bindings() {
    let source = r#"
const client = {};
async function finish() {
    client.release();
    await pool.query("select 1");
}
async function nested() {
    const client = await pool.connect();
    async function inner() {
        client.release();
        await pool.query("select 1");
    }
    await inner();
    client.release();
}
async function run() {
    const client = await pool.connect();
    await finish();
    client.release();
}
"#;
    let facts = extract_held_client(source);
    let module_guard = facts
        .closure_guards
        .iter()
        .filter(|guard| guard.name == "client")
        .map(|guard| guard.name_scope)
        .collect::<Vec<_>>();
    let run_checkout = facts
        .checkouts
        .iter()
        .find(|checkout| checkout.owner.is_some() && checkout.client_names == ["client".to_owned()])
        .expect("run checkout");
    let run_scope = run_checkout.client_scopes.first().copied().flatten();
    assert!(run_scope.is_some());
    // The module helper, the nested helper (sharing the caller's binding), and
    // the shadowing caller each resolve `client` to a different lexical scope.
    let distinct: crate::fx::FxHashSet<_> = module_guard.iter().copied().collect();
    assert_eq!(
        distinct.len(),
        3,
        "expected three distinct scopes: {distinct:?}"
    );
    assert!(
        distinct.contains(&run_scope),
        "caller guard resolves the caller binding: {distinct:?}"
    );
}

#[test]
fn held_client_scopes_record_block_local_checkouts() {
    let source = r#"
async function run(client: unknown) {
    {
        const client = await pool.connect();
        client.release();
    }
}
async function deeper() {
    {
        {
            const client = await pool.connect();
            client.release();
        }
    }
}
async function switched(kind: string) {
    switch (kind) {
        case "a":
            const client = await pool.connect();
            client.release();
    }
}
"#;
    let facts = extract_held_client(source);
    let scopes: Vec<_> = facts
        .checkouts
        .iter()
        .map(|checkout| checkout.client_scopes.clone())
        .collect();
    // `run` and `deeper` declare the checkout directly in a block, so each gets that
    // block's scope; the switch case has no block scope of its own and stays unresolved.
    assert_eq!(scopes.len(), 3, "{scopes:?}");
    assert!(scopes[0][0].is_some(), "block-local checkout: {scopes:?}");
    assert!(scopes[1][0].is_some(), "doubly nested checkout: {scopes:?}");
    assert_eq!(scopes[2], [None], "switch-case checkout: {scopes:?}");
    assert_ne!(scopes[0], scopes[1]);
}

#[test]
fn held_client_scopes_resolve_top_level_checkout_despite_nested_shadow() {
    let source = r#"
async function run(other: { client: unknown }) {
    const client = await pool.connect();
    {
        const { client } = other;
        await pool.query("select 1");
    }
    client.release();
}
"#;
    let facts = extract_held_client(source);
    assert!(facts
        .checkouts
        .iter()
        .all(|checkout| checkout.client_scopes.iter().all(Option::is_some)));
    let shadowed = facts
        .checkouts
        .iter()
        .find(|checkout| checkout.hidden_names == ["client".to_owned()])
        .expect("the shadow region keeps the hidden alias");
    assert!(shadowed.client_names.is_empty());
    assert!(shadowed.hidden_scopes[0].is_some());
}

#[test]
fn resolving_an_unrelated_block_leaves_checkout_scopes_unchanged() {
    let mut scopes = super::extract_held_client_block_scopes::PendingScopes::default();
    let mut facts = extract_held_client(include_str!(
        "../../../../test-cases/rules/postgres-held-client-imported-calls/fixture/same-file-helper-shadowing/src/aliases.ts"
    ));
    let before = facts.checkouts.clone();
    assert!(!before.is_empty());
    scopes.resolve(1, 2, &mut facts.checkouts);
    assert_eq!(facts.checkouts, before);
}
