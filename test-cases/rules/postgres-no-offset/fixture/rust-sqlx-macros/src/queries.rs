use sqlx as db;
use ::sqlx::{query as run, query_as as records, query_scalar as shadowed};
use crate::other::query as unrelated;

fn queries(dynamic: &str) {
    sqlx::query!("SELECT id FROM accounts OFFSET 1");
    db::query_scalar!("SELECT id FROM accounts OFFSET 2");
    run("SELECT id FROM accounts OFFSET 3");
    records!(
        Account,
        r#"SELECT id FROM accounts
        OFFSET 4"#,
    );
    ::sqlx::query!(dynamic);
    unrelated("SELECT id FROM accounts OFFSET 5");
    let shadowed = |_: &str| {};
    shadowed("SELECT id FROM accounts OFFSET 6");
    ::sqlx::query!("SELECT id FROM accounts LIMIT 10");
}

fn local_macro() {
    macro_rules! local { ($sql:literal) => {} }
    local!("SELECT id FROM accounts OFFSET 7");
}
