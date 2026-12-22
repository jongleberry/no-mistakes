// no-mistakes-disable-file test-correspondence: binding identity integration coverage spans the scope, apply, join and record modules end-to-end
use crate::prepared::rust_sql::calls;

use super::tests::call;

#[test]
fn the_same_local_bound_twice_has_equal_bound_parameters_for_each_initializer_kind() {
    // Handle::Text keeps the binding identity main's Handle::Value had, so a
    // local composed any of these ways binds with one identity per binding.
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
