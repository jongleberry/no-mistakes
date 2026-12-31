use no_mistakes_postgres_sql::statements::{
    SCALAR_BUILTINS as SCALAR, SET_RETURNING_BUILTINS as SET_RETURNING,
};

#[test]
fn keyed_lookup_ordinary_function_inventory_matches_postgres() {
    use std::collections::BTreeSet;
    let Ok(connection) = std::env::var("NO_MISTAKES_TEST_POSTGRES_URL") else {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must supply the real PostgreSQL lane"
        );
        return;
    };
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-no-duplicate-keyed-lookups/fixture/review-aggregate-demand/ordinary-catalog-functions.sql"));
    let bundled = include_str!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../no-mistakes-postgres-sql/src/statements/keyed_lookups/catalog-scalar-names.txt"
    ));
    let mut command = std::process::Command::new("psql");
    no_mistakes_core::postgres_catalog::connection_environment(&connection, &mut command).unwrap();
    let output = command
        .args([
            "-X",
            "--no-password",
            "-At",
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            sql,
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "pg_proc query failed");
    let names = String::from_utf8(output.stdout).unwrap();
    let live: BTreeSet<_> = names.lines().collect();
    let expected: BTreeSet<_> = bundled
        .split_ascii_whitespace()
        .map(|entry| entry.trim_start_matches('+'))
        .collect();
    let missing: Vec<_> = live.difference(&expected).collect();
    let obsolete: Vec<_> = expected.difference(&live).collect();
    assert!(
        missing.is_empty() && obsolete.is_empty(),
        "ordinary PostgreSQL function names: missing {missing:?}, obsolete {obsolete:?}"
    );
}

#[test]
fn every_catalog_set_returning_function_is_known() {
    let Ok(connection) = std::env::var("NO_MISTAKES_TEST_POSTGRES_URL") else {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must supply the real PostgreSQL lane"
        );
        return;
    };
    let mut command = std::process::Command::new("psql");
    no_mistakes_core::postgres_catalog::connection_environment(&connection, &mut command).unwrap();
    let output = command.args(["-X", "--no-password", "-At", "-v", "ON_ERROR_STOP=1", "-c",
                "SELECT DISTINCT proname FROM pg_proc WHERE pronamespace = 'pg_catalog'::regnamespace AND proretset ORDER BY proname"])
            .output().unwrap();
    assert!(output.status.success(), "pg_proc query failed");
    let names = String::from_utf8(output.stdout).unwrap();
    let missing: Vec<_> = names
        .lines()
        .filter(|name| !SET_RETURNING.contains(name))
        .collect();
    assert!(
        missing.is_empty(),
        "unclassified set-returning built-ins: {missing:?}"
    );
}

#[test]
fn trusted_scalar_builtin_inventory_matches_postgres_cardinality() {
    let Ok(connection) = std::env::var("NO_MISTAKES_TEST_POSTGRES_URL") else {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must supply the real PostgreSQL lane"
        );
        return;
    };
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog/scalar-builtin-catalog.sql"));
    let mut command = std::process::Command::new("psql");
    no_mistakes_core::postgres_catalog::connection_environment(&connection, &mut command).unwrap();
    let output = command
        .args([
            "-X",
            "--no-password",
            "-At",
            "-v",
            "ON_ERROR_STOP=1",
            "-c",
            sql,
        ])
        .output()
        .unwrap();
    assert!(output.status.success(), "function catalog query failed");
    let names = String::from_utf8(output.stdout).unwrap();
    let catalog: std::collections::BTreeMap<_, _> = names
        .lines()
        .map(|line| line.split_once('|').unwrap())
        .collect();
    for name in SCALAR {
        assert_eq!(
            catalog.get(name),
            Some(&"f"),
            "trusted scalar builtin {name} must exist and have no set-returning overload"
        );
    }
}
