// no-mistakes-disable-file test-correspondence: the live catalog comparison runs in the register crate PostgreSQL lane

#[test]
fn builtin_scalar_type_inventory_matches_postgres_array_cardinality() {
    let Ok(connection) = std::env::var("NO_MISTAKES_TEST_POSTGRES_URL") else {
        assert!(
            std::env::var_os("CI").is_none(),
            "CI must supply the real PostgreSQL lane"
        );
        return;
    };
    let sql = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog/finite-builtin-scalar-types.sql"));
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
    assert!(
        output.status.success(),
        "PostgreSQL type inventory query failed"
    );
    let names = String::from_utf8(output.stdout).unwrap();
    let expected = include_str!(concat!(env!("CARGO_MANIFEST_DIR"), "/../../test-cases/rules/postgres-bounded-statements/fixture/catalog/finite-builtin-scalar-types.txt"));
    assert_eq!(
        names.lines().collect::<Vec<_>>(),
        expected.lines().collect::<Vec<_>>()
    );
}
