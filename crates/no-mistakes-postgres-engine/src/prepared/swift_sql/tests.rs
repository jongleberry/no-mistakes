use super::extract;
use crate::EmbeddedSqlKind;

#[test]
fn extracts_proven_postgresnio_closures_and_reports_unproven() {
    let source = r#"
import PostgresNIO

func run(client: PostgresClient, unknown: OtherClient, id: Int) async throws {
    try await client.withConnection { conn in
        _ = try await conn.query("SELECT id FROM accounts OFFSET 10", logger: logger)
        _ = try await conn.simpleQuery("""
            SELECT id
            FROM accounts
            OFFSET 20
            """)
        _ = try await conn.query("SELECT id FROM accounts WHERE id = \(id)", logger: logger)
    }

    try await client.withTransaction { tx in
        _ = try await tx.query(PostgresQuery(unsafeSQL: "SELECT id FROM accounts OFFSET 30"), logger: logger)
    }

    try await client.withConnection {
        _ = try await $0.query("SELECT id FROM accounts OFFSET 40", logger: logger)
    }

    try await unknown.withConnection { conn in
        _ = try await conn.query("SELECT id FROM accounts OFFSET 50", logger: logger)
    }
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 6);
    assert_eq!(calls[5].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[0].callee, "query");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 10")
    );
    assert_eq!(calls[1].callee, "simpleQuery");
    assert_eq!(calls[1].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT id\nFROM accounts\nOFFSET 20")
    );
    assert_eq!(calls[2].callee, "query");
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[3].callee, "query");
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[3].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 30")
    );
    assert_eq!(calls[4].callee, "query");
    assert_eq!(calls[4].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[4].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 40")
    );
}

#[test]
fn handles_explicit_imports_raw_strings_non_trailing_closures_and_mutations() {
    let source = r##"
import struct PostgresNIO.PostgresClient
import class PostgresNIO.PostgresConnection

extension Helper {
    func run(cfg: Config, flag: Bool, unknown: OtherConn, logger: Logger) async throws {
        let client = PostgresNIO.PostgresClient(configuration: cfg)
        try await client.withConnection(closure: { (conn: PostgresConnection) in
            _ = try await conn.query(#"SELECT "id" FROM accounts OFFSET 1"#, logger: logger)
        })

        let direct = try await PostgresConnection.connect(configuration: cfg, id: 1, logger: logger)
        try await direct.withTransaction { tx in
            _ = try await tx.simpleQuery(#"""
                SELECT id
                FROM accounts
                OFFSET 2
                """#)
            _ = try await tx.query("SELECT \"id\"\n\r\t\'\0\\ FROM accounts OFFSET 4", logger: logger)
            _ = try await tx.query("SELECT \u{41} FROM accounts OFFSET 5", logger: logger)
        }

        var conn = direct
        if flag {
            conn = unknown
        }
        _ = try await conn.query("SELECT id FROM accounts OFFSET 3", logger: logger)
    }
}
"##;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[4].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT \"id\" FROM accounts OFFSET 1")
    );
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT id\nFROM accounts\nOFFSET 2")
    );
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn reports_swift_syntax_errors() {
    let err = extract("import PostgresNIO\nfunc broken( {").unwrap_err();
    assert!(err.contains("Swift syntax"));
}

#[test]
fn unresolved_factory_receiver() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/Factory.swift"
    ))
    .unwrap();
    assert_eq!(calls.len(), 1);
    for call in calls {
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic);
        assert!(call.sql_text.is_none());
    }
}

#[test]
fn retains_unproven_executors() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/Unresolved.swift"
    ))
    .unwrap();
    let lines: Vec<_> = calls
        .iter()
        .filter(|call| call.kind == EmbeddedSqlKind::Dynamic)
        .map(|call| call.line)
        .collect();
    assert_eq!(lines, [4, 5, 6, 7, 9, 13, 14, 15, 16, 16, 18]);
}

#[test]
fn review_raw_escapes() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/Escapes.swift"
    ))
    .unwrap();
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT 1 -- comment\nOFFSET 10")
    );
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT 2 -- \\#n\nOFFSET 20\n\nLIMIT 1")
    );
    let positions = &calls[1].sql_source_positions;
    assert_eq!(positions[1].source_line, 6);
    assert_eq!(positions[2].source_line, 7);
    assert_eq!(positions[3].source_line, 8);
}

#[test]
fn nested_loop_patterns_preserve_outer_receivers() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/Flow.swift"
    ))
    .unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        texts,
        [
            None,
            Some("SELECT 2"),
            Some("SELECT 3 OFFSET 1"),
            Some("SELECT 4"),
            Some("SELECT 5 OFFSET 1"),
            Some("SELECT 6"),
            Some("SELECT 7 OFFSET 1"),
            Some("SELECT 8"),
            Some("SELECT 9 OFFSET 1"),
            Some("SELECT 10"),
            None,
            Some("SELECT 12 OFFSET 1"),
        ]
    );
}

#[test]
fn loop_restores_receiver_and_literal() {
    let calls = extract(include_str!(
        "../../../../../test-cases/rules/postgres-no-offset/fixture/native-bindings/src/Bindings.swift"
    )).unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        texts,
        [
            None,
            Some("SELECT 2 OFFSET 2"),
            Some("SELECT 3"),
            None,
            Some("SELECT 5"),
            Some("SELECT 4 OFFSET 4"),
        ]
    );
}
