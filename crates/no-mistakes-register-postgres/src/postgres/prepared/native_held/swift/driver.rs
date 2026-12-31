//! Whether a Swift module is a PostgreSQL driver.

/// Takes the name after `import`, which can go on to one type: `PostgresNIO.PostgresRow`.
pub(super) fn is_driver(import: &str) -> bool {
    let module = import.split('.').next().unwrap_or(import);
    matches!(
        module,
        "FluentPostgresDriver" | "PostgresKit" | "PostgresNIO"
    )
}
