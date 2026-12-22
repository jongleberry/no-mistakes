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
    assert_eq!(calls.len(), 3);
    for call in &calls {
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic);
        assert!(call.sql_text.is_none());
        assert!(call
            .unproven_receiver_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.factory_names.contains("makeConnection")));
    }
    assert!(calls[1]
        .unproven_receiver_evidence
        .as_ref()
        .is_some_and(|evidence| evidence.factory_names.contains("prepare")));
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
    assert_eq!(lines, [4, 5, 6, 9, 13, 14, 15, 16, 16, 18]);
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
            None,
            None,
            Some("SELECT 3 OFFSET 3"),
            None,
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

#[test]
fn annotated_declarations_and_bare_factory_calls() {
    let source = r#"
import PostgresNIO

func annotated(cfg: PostgresClientConfiguration, logger: Logger) async throws {
    let client: PostgresClient = PostgresClient(configuration: cfg)
    try await client.withConnection { conn in
        _ = try await conn.query("SELECT 1 OFFSET 1", logger: logger)
    }

    let direct: PostgresConnection = connectDirect()
    _ = try await direct.query("SELECT 2 OFFSET 2", logger: logger)

    let mystery: MysteryConnection = makeConnection()
    try await mystery.withConnection { conn in
        _ = try await conn.query("SELECT 3 OFFSET 3", logger: logger)
    }
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 3);
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[0].sql_text.as_deref(), Some("SELECT 1 OFFSET 1"));
    assert_eq!(calls[1].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
    let evidence = calls[2]
        .unproven_receiver_evidence
        .as_ref()
        .expect("mystery connection keeps receiver evidence");
    assert!(evidence.factory_names.contains("makeConnection"));
    assert!(evidence.type_names.contains("MysteryConnection"));
}

#[test]
fn review_binding_chains_annotations_and_reassignment() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/Review.swift"
    ))
    .unwrap();
    assert_eq!(calls.len(), 13);

    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[0].sql_text, None);
    assert!(calls[0]
        .unproven_receiver_evidence
        .as_ref()
        .is_some_and(|evidence| evidence.factory_names.contains("makeCache")));

    assert_eq!(calls[1].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[1].sql_text.as_deref(), Some("SELECT 2 OFFSET 2"));

    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[2].unproven_receiver_evidence, None);
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[3].sql_text.as_deref(), Some("SELECT 4 OFFSET 4"));
    assert_eq!(calls[4].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[4].unproven_receiver_evidence, None);
    assert_eq!(calls[5].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[5].unproven_receiver_evidence, None);
    assert_eq!(calls[6].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[6].unproven_receiver_evidence, None);
    let rooted = calls[7]
        .unproven_receiver_evidence
        .as_ref()
        .expect("custom static type survives a previously driver-rooted value");
    assert!(rooted.type_names.contains("DatabaseClient"));
    assert!(rooted.factory_names.contains("makeDatabaseClient"));
    let inferred_rooted = calls[8]
        .unproven_receiver_evidence
        .as_ref()
        .expect("an unproven reassignment replaces heuristic chain proof");
    assert!(inferred_rooted.type_names.is_empty());
    assert!(inferred_rooted.factory_names.contains("makeDatabaseClient"));
    assert_eq!(calls[9].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[9].unproven_receiver_evidence, None);
    assert_eq!(calls[10].kind, EmbeddedSqlKind::Dynamic);
    assert!(calls[10]
        .unproven_receiver_evidence
        .as_ref()
        .is_some_and(|evidence| evidence.factory_names.contains("reconnect")));
    let typed = calls[11]
        .unproven_receiver_evidence
        .as_ref()
        .expect("variable reassignment keeps its declared type");
    assert!(typed.type_names.contains("DatabaseClient"));
    assert!(typed
        .factory_names
        .contains("makeReplacementDatabaseClient"));
    assert_eq!(calls[12].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[12].unproven_receiver_evidence, None);
}

#[test]
fn postgres_client_direct_executor_reads_sql() {
    let source = r#"
import PostgresNIO

func direct(client: PostgresClient, logger: Logger) async throws {
    _ = try await client.query("SELECT id FROM accounts OFFSET 10", logger: logger)
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 1);
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 10")
    );
}

#[test]
fn loop_mutations_invalidate_both_queries_but_read_only_methods_preserve_literals() {
    let calls = extract(include_str!(
        "../../../../../test-cases/swift-postgresnio/LoopMutations.swift"
    ))
    .unwrap();
    assert_eq!(calls.len(), 24);
    for (index, call) in calls.iter().enumerate() {
        assert_eq!(
            call.sql_text.as_deref(),
            (index >= 18).then_some("SELECT 1 OFFSET 1"),
            "line {}",
            call.line
        );
    }
}

#[test]
fn unknown_string_methods_cannot_change_a_let() {
    let calls = extract(include_str!(
        "../../../../../test-cases/rules/postgres-no-offset/fixture/native-branches/src/Immutable.swift"
    )).unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(texts, [Some("SELECT 1 OFFSET 1"), Some("SELECT 2"), None]);
}
