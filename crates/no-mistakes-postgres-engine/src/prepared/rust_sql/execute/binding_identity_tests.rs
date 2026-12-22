// no-mistakes-disable-file test-correspondence: binding identity integration coverage spans the scope, apply, join and record modules end-to-end
use crate::prepared::rust_sql::calls;

use super::tests::call;

#[test]
fn the_same_local_bound_twice_has_equal_bound_parameters_for_each_initializer_kind() {
    // A local composed any of these ways binds with one identity per binding.
    for (name, initializer) in [
        ("format", r#"let local = format!("{}", value);"#),
        ("vec", r#"let local = vec![value];"#),
        ("literal", r#"let local = "lit".to_owned();"#),
        ("concat", r#"let local = value.to_owned() + "!";"#),
        (
            "match",
            r#"let local = match flag { true => "a", false => "b" };"#,
        ),
    ] {
        let source = format!(
            r#"
            async fn run(pool: sqlx::PgPool, value: &str, flag: bool) -> Result<(), sqlx::Error> {{
                {initializer}
                sqlx::query("SELECT id FROM items WHERE a = $1 AND b = $2")
                    .bind(&local)
                    .bind(&local)
                    .fetch_one(&pool)
                    .await?;
                Ok(())
            }}
            "#
        );
        let parsed = calls(&source).unwrap();
        let found = call(&source, "FROM items", &parsed);
        let parameters = &found.bound_parameters;
        assert_eq!(parameters.len(), 2, "{name}: {parameters:?}");
        assert!(
            parameters[0].is_some() && parameters[0] == parameters[1],
            "{name}: the same local binds with equal identities: {parameters:?}"
        );
    }
}

// `+=` rebinds to a changed value: a bind after it carries a new identity, so
// it can never match the row a bind before it locked. `push_str` mutates in
// place and keeps the identity, as on main.
#[test]
fn a_compound_assign_starts_a_new_identity_while_push_str_keeps_it() {
    let compound = calls(
        r#"
        async fn run(pool: sqlx::PgPool, prefix: &str) -> Result<(), sqlx::Error> {
            let mut key = format!("{prefix}");
            sqlx::query("SELECT id FROM items WHERE a = $1").bind(&key).fetch_one(&pool).await?;
            key += "-next";
            sqlx::query("UPDATE items SET b = 1 WHERE a = $1").bind(&key).execute(&pool).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    let lock = call("", "FROM items", &compound);
    let write = call("", "UPDATE items", &compound);
    assert!(lock.bound_parameters[0].is_some());
    assert!(write.bound_parameters[0].is_some());
    assert_ne!(lock.bound_parameters, write.bound_parameters);

    let pushed = calls(
        r#"
        async fn run(pool: sqlx::PgPool, prefix: &str) -> Result<(), sqlx::Error> {
            let mut key = format!("{prefix}");
            sqlx::query("SELECT id FROM items WHERE a = $1").bind(&key).fetch_one(&pool).await?;
            key.push_str("-next");
            sqlx::query("UPDATE items SET b = 1 WHERE a = $1").bind(&key).execute(&pool).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    let lock = call("", "FROM items", &pushed);
    let write = call("", "UPDATE items", &pushed);
    assert!(lock.bound_parameters[0].is_some());
    assert_eq!(lock.bound_parameters, write.bound_parameters);
}

// A reassignment inside a loop joins two different identities at the loop
// head: the bind identity drops, while the text alternatives stay checkable.
#[test]
fn a_loop_reassignment_drops_the_joined_identity() {
    let parsed = calls(
        r#"
        async fn run(pool: sqlx::PgPool, prefix: &str, rounds: u32) -> Result<(), sqlx::Error> {
            let mut key = format!("{prefix}");
            sqlx::query("SELECT id FROM items WHERE a = $1").bind(&key).fetch_one(&pool).await?;
            let mut round = 0;
            while round < rounds {
                key += "-next";
                round += 1;
            }
            sqlx::query("UPDATE items SET b = 1 WHERE a = $1").bind(&key).execute(&pool).await?;
            Ok(())
        }
        "#,
    )
    .unwrap();
    let lock = call("", "FROM items", &parsed);
    let write = call("", "UPDATE items", &parsed);
    assert!(lock.bound_parameters[0].is_some());
    assert!(write.bound_parameters[0].is_none());
}
