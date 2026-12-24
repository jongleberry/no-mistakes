use super::extract;
use crate::EmbeddedSqlKind;

#[test]
fn extracts_proven_npgsql_commands_and_transactions_and_reports_unproven() {
    let source = r#"
using Npgsql;

class Repo {
    async Task Run(string cs, object unknownConn, object unknownTx) {
        await using var conn = new NpgsqlConnection(cs);
        await using var tx = await conn.BeginTransactionAsync();
        await using var cmd = new NpgsqlCommand("SELECT id FROM accounts OFFSET 10", conn, tx);
        await cmd.ExecuteReaderAsync();

        await using var ds = NpgsqlDataSource.Create(cs);
        await using var dsCmd = ds.CreateCommand(@"SELECT id
FROM accounts
OFFSET 20");
        await dsCmd.ExecuteNonQueryAsync();

        using var created = conn.CreateCommand();
        created.Transaction = tx;
        created.CommandText = "SELECT id FROM accounts OFFSET 30";
        created.ExecuteScalar();

        var computed = "SELECT " + "id";
        using var dynCmd = new NpgsqlCommand(computed, conn);
        dynCmd.ExecuteReader();

        using var badTxCmd = new NpgsqlCommand("SELECT id FROM accounts OFFSET 40", conn, unknownTx);
        badTxCmd.ExecuteReader();

        using var badConnCmd = new NpgsqlCommand("SELECT id FROM accounts OFFSET 50", unknownConn);
        badConnCmd.ExecuteReader();

        using var noConnCmd = new NpgsqlCommand("SELECT id FROM accounts OFFSET 60");
        noConnCmd.ExecuteReader();
    }
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 7);
    assert!(calls[4..]
        .iter()
        .all(|c| c.kind == EmbeddedSqlKind::Dynamic));
    assert_eq!(calls[0].callee, "ExecuteReaderAsync");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 10")
    );
    assert_eq!(calls[1].callee, "ExecuteNonQueryAsync");
    assert_eq!(calls[1].kind, EmbeddedSqlKind::Inline);
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT id\nFROM accounts\nOFFSET 20")
    );
    assert_eq!(calls[2].callee, "ExecuteScalar");
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[3].callee, "ExecuteReader");
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[3].sql_text, None);
}

#[test]
fn handles_aliases_raw_strings_initializers_and_control_flow() {
    let source = r#"
using static System.Console;
using Pg = Npgsql;
using PgCmd = Npgsql.NpgsqlCommand;

namespace App;

class Advanced {
    async Task Run(global::Npgsql.NpgsqlConnection paramConn, Pg.NpgsqlTransaction paramTx, bool flag, object other) {
        using var ds = Pg.NpgsqlDataSource.Create("Host=localhost");
        using var opened = await ds.OpenConnectionAsync();
        PgCmd implicitCmd = new(cmdText: "SELECT \"id\"\nFROM accounts OFFSET 1", connection: opened, transaction: paramTx);
        implicitCmd.ExecuteReader();

        using var initCmd = new Pg.NpgsqlCommand {
            Connection = paramConn,
            Transaction = paramTx,
            CommandText = """
                SELECT id
                FROM accounts
                OFFSET 2
                """
        };
        initCmd.ExecuteNonQuery();

        using var singleRaw = new Pg.NpgsqlCommand("""SELECT id FROM accounts OFFSET 3""", paramConn);
        singleRaw.ExecuteScalar();

        var branchConn = paramConn;
        if (flag) {
            branchConn = other;
        } else {
            new Pg.NpgsqlCommand("SELECT id FROM accounts OFFSET 4", branchConn).ExecuteReader();
        }
        new Pg.NpgsqlCommand("SELECT id FROM accounts OFFSET 5", branchConn).ExecuteReader();

        var loopConn = paramConn;
        for (int i = 0; i < 2; i++) {
            loopConn = other;
            new Pg.NpgsqlCommand("SELECT id FROM accounts OFFSET 6", loopConn).ExecuteReader();
        }

        try {
            var tryConn = paramConn;
            Action<object> fn = (tryConn) => {
                new Pg.NpgsqlCommand("SELECT id FROM accounts OFFSET 7", tryConn).ExecuteReader();
            };
            fn(other);
        } catch {
        }

        using (var scoped = new Pg.NpgsqlConnection("Host=localhost")) {
            using (var c = new Pg.NpgsqlCommand("SELECT '\\t\\r\\n\\'\\0\\\\' FROM accounts OFFSET 8", scoped)) {
                c.ExecuteReader();
            }
        }

        void LocalHelper(Pg.NpgsqlConnection localConn) =>
            new Pg.NpgsqlCommand("SELECT id FROM accounts OFFSET 9", localConn).ExecuteReader();
        LocalHelper(paramConn);
    }
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 9);
    assert!(calls[4..7]
        .iter()
        .all(|c| c.kind == EmbeddedSqlKind::Dynamic));
    assert_eq!(
        calls[0].sql_text.as_deref(),
        Some("SELECT \"id\"\nFROM accounts OFFSET 1")
    );
    assert_eq!(
        calls[1].sql_text.as_deref(),
        Some("SELECT id\nFROM accounts\nOFFSET 2")
    );
    assert_eq!(
        calls[2].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 3")
    );
    assert_eq!(
        calls[3].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 4")
    );
    assert_eq!(calls[7].callee, "ExecuteReader");
    assert_eq!(
        calls[8].sql_text.as_deref(),
        Some("SELECT id FROM accounts OFFSET 9")
    );
}

#[test]
fn reports_csharp_syntax_errors() {
    let err = extract("using Npgsql; class Broken { void F( { }").unwrap_err();
    assert!(err.contains("C# syntax"));
}

#[test]
fn npgsql_slots_and_aliases() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Bindings.cs"
    ))
    .unwrap();
    let sql: Vec<_> = calls
        .iter()
        .filter_map(|call| call.sql_text.as_deref())
        .collect();
    assert_eq!(sql, ["SELECT 1 OFFSET 1", "SELECT 3"]);
}

#[test]
fn command_property_assignments() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Assignments.cs"
    ))
    .unwrap();
    let sql: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        sql,
        [Some("SELECT 1 OFFSET 10"), Some("SELECT 1 OFFSET 10"), None]
    );
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
}

#[test]
fn imported_command_factories() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Factories.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 4);
    for call in &calls {
        assert_eq!(call.kind, EmbeddedSqlKind::Dynamic);
        assert!(call.sql_text.is_none());
        assert!(call
            .unproven_receiver_evidence
            .as_ref()
            .is_some_and(|evidence| evidence.factory_names.contains("MakeCommand")));
    }
    assert!(calls[3]
        .unproven_receiver_evidence
        .as_ref()
        .is_some_and(|evidence| evidence.factory_names.contains("Configure")));
}

#[test]
fn retains_unproven_executors() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Unresolved.cs"
    ))
    .unwrap();
    let lines: Vec<_> = calls
        .iter()
        .filter(|call| call.kind == EmbeddedSqlKind::Dynamic)
        .map(|call| call.line)
        .collect();
    assert_eq!(lines, [3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 17, 20]);
    let sql: Vec<_> = calls
        .iter()
        .filter_map(|call| call.sql_text.as_deref())
        .collect();
    assert_eq!(sql, ["SELECT 4", "SELECT 4", "SELECT 5"]);
}

#[test]
fn review_lambda_mutation() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Lambda.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 5);
    assert_eq!(calls[4].sql_text.as_deref(), Some("SELECT 5"));
    assert!(calls[..4]
        .iter()
        .all(|call| call.kind == EmbeddedSqlKind::Dynamic));
}

#[test]
fn command_alternatives_and_loop_aliases() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Flow.cs"
    ))
    .unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        texts,
        [
            Some("SELECT 1 OFFSET 1"),
            Some("SELECT 2"),
            Some("SELECT 3 OFFSET 1"),
            Some("SELECT 4"),
            Some("SELECT 5 OFFSET 1"),
            Some("SELECT 6"),
            Some("SELECT 7 OFFSET 1"),
            Some("SELECT 8"),
            None,
            None,
            Some("SELECT 14 OFFSET 1"),
            None,
            Some("SELECT 3 OFFSET 3"),
            Some("SELECT 4"),
            Some("SELECT 5"),
        ]
    );
}

#[test]
fn ternary_and_local_alias_execution() {
    let calls = extract(include_str!(
        "../../../../../test-cases/rules/postgres-no-offset/fixture/native-bindings/src/Bindings.cs"
    ))
    .unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(
        texts,
        [
            Some("SELECT 1 OFFSET 10"),
            Some("SELECT 2"),
            Some("SELECT 3"),
            Some("SELECT 4"),
            None,
            Some("SELECT 5"),
        ]
    );
}

#[test]
fn annotated_factory_bindings_and_creation_fallbacks() {
    let source = r#"
using Npgsql;

class Annotated {
    async Task Run(NpgsqlConnection conn, string cs) {
        NpgsqlDataSource ds = MakeSource();
        await using var opened = await ds.OpenConnectionAsync();
        using var proven = new NpgsqlCommand("SELECT 1 OFFSET 1", opened);
        proven.ExecuteReader();

        NpgsqlCommand pipelined = conn.Pipeline();
        pipelined.CommandText = "SELECT 2 OFFSET 2";
        pipelined.ExecuteNonQuery();

        DatabaseCommand implicitCreated = new();
        implicitCreated.ExecuteScalar();

        NpgsqlCommand cmd = unresolvedConn.CreateCommand();
        cmd.CommandText = "SELECT 3 OFFSET 3";
        cmd.ExecuteReader();

        CustomConn custom = mysteryConn.OpenConnection();
        custom.ExecuteNonQuery();

        var chained = MakeFactory()();
    }
}
"#;
    let calls = extract(source).unwrap();
    assert!(calls.len() >= 4);
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Inline);
    assert_eq!(calls[0].sql_text.as_deref(), Some("SELECT 1 OFFSET 1"));
    let implicit = calls
        .iter()
        .find(|call| call.callee == "ExecuteScalar")
        .expect("implicitCreated executor call");
    assert_eq!(implicit.kind, EmbeddedSqlKind::Dynamic);
    assert!(implicit
        .unproven_receiver_evidence
        .as_ref()
        .is_some_and(|evidence| evidence.type_names.contains("DatabaseCommand")));
    let factory_cmd = calls
        .iter()
        .filter(|call| call.callee == "ExecuteReader")
        .nth(1)
        .expect("unresolvedConn.CreateCommand executor call");
    assert_eq!(factory_cmd.kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(factory_cmd.sql_text, None);
}

#[test]
fn review_type_evidence_chains_and_reassignment() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/Review.cs"
    ))
    .unwrap();
    assert_eq!(calls.len(), 17);

    for call in &calls[..2] {
        let evidence = call
            .unproven_receiver_evidence
            .as_ref()
            .expect("constructed receiver keeps type evidence");
        assert!(evidence.type_names.contains("ConcreteDatabaseCommand"));
        assert!(evidence.type_names.contains("DatabaseCommand"));
    }
    assert_eq!(calls[2].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[2].unproven_receiver_evidence, None);
    assert_eq!(calls[3].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[3].unproven_receiver_evidence, None);
    let evidence = calls[4]
        .unproven_receiver_evidence
        .as_ref()
        .expect("reassigned receiver keeps only its static type evidence");
    assert!(evidence.type_names.contains("DatabaseCommand"));
    assert!(!evidence.type_names.contains("ConcreteDatabaseCommand"));
    assert!(evidence.factory_names.contains("ReconnectCommand"));
    assert!(!evidence.factory_names.contains("CreateCommand"));
    let inferred = calls[5]
        .unproven_receiver_evidence
        .as_ref()
        .expect("var reassignment keeps its inferred constructor type");
    assert!(inferred.type_names.contains("ConcreteDatabaseCommand"));
    assert!(!inferred.type_names.contains("DatabaseCommand"));
    let alias = calls[6]
        .unproven_receiver_evidence
        .as_ref()
        .expect("var alias reassignment keeps the source static type");
    assert!(alias.type_names.contains("ConcreteDatabaseCommand"));
    let dynamic = calls[7]
        .unproven_receiver_evidence
        .as_ref()
        .expect("dynamic reassignment keeps only value evidence");
    assert!(!dynamic.type_names.contains("ConcreteDatabaseCommand"));
    assert!(!dynamic.type_names.contains("DatabaseCommand"));
    assert_eq!(calls[8].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[8].unproven_receiver_evidence, None);
    assert_eq!(calls[9].unproven_receiver_evidence, None);
    let rooted = calls[10]
        .unproven_receiver_evidence
        .as_ref()
        .expect("custom static type survives a previously driver-rooted value");
    assert!(rooted.type_names.contains("DatabaseCommand"));
    assert!(rooted.factory_names.contains("ReconnectCommand"));
    let inferred_rooted = calls[11]
        .unproven_receiver_evidence
        .as_ref()
        .expect("an unproven reassignment replaces heuristic chain proof");
    assert!(inferred_rooted.type_names.is_empty());
    assert!(inferred_rooted.factory_names.contains("ReconnectCommand"));
    assert_eq!(calls[12].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[12].unproven_receiver_evidence, None);
    assert_eq!(calls[13].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[13].unproven_receiver_evidence, None);
    assert_eq!(calls[14].callee, "ExecuteNonQuery");
    assert_eq!(calls[14].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[14].unproven_receiver_evidence, None);
    let parameter = calls[15]
        .unproven_receiver_evidence
        .as_ref()
        .expect("parameter reassignment keeps its declared type");
    assert!(parameter.type_names.contains("DatabaseCommand"));
    assert!(parameter.factory_names.contains("MakeReplacementCommand"));
    assert_eq!(calls[16].kind, EmbeddedSqlKind::Dynamic);
    assert_eq!(calls[16].unproven_receiver_evidence, None);
}

#[test]
fn npgsql_builders_stay_unresolved_and_generic_type_arguments_are_evidence() {
    let source = r#"
using Npgsql;

class Construction {
    async Task Run(string cs, IServiceProvider sp, NpgsqlDataSourceBuilder seed) {
        var built = new NpgsqlDataSourceBuilder(cs).Build();
        var builtConnection = built.OpenConnection();
        var builtCommand = builtConnection.CreateCommand();
        builtCommand.CommandText = "SELECT 1";
        builtCommand.ExecuteReader();

        var slim = new NpgsqlSlimDataSourceBuilder(cs).Build();
        var slimConnection = await slim.OpenConnectionAsync();
        var slimCommand = slimConnection.CreateCommand();
        slimCommand.CommandText = "SELECT 2";
        await slimCommand.ExecuteNonQueryAsync();

        var seeded = seed.Build();
        var seededConnection = seeded.OpenConnection();
        var seededCommand = seededConnection.CreateCommand();
        seededCommand.CommandText = "SELECT 3";
        seededCommand.ExecuteReader();

        var injected = sp.GetRequiredService<NpgsqlDataSource>();
        var injectedConnection = injected.OpenConnection();
        var injectedCommand = injectedConnection.CreateCommand();
        injectedCommand.CommandText = "SELECT 4";
        injectedCommand.ExecuteReader();
    }
}
"#;
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 4);
    assert!(calls
        .iter()
        .all(|call| call.kind == EmbeddedSqlKind::Dynamic));
    assert_eq!(calls[0].unproven_receiver_evidence, None);
    assert_eq!(calls[1].unproven_receiver_evidence, None);
    assert_eq!(calls[2].unproven_receiver_evidence, None);
    let evidence = calls[3]
        .unproven_receiver_evidence
        .as_ref()
        .expect("generic type argument remains receiver evidence");
    assert!(evidence.type_names.contains("NpgsqlDataSource"));
    assert!(evidence.factory_names.contains("GetRequiredService"));
    assert!(evidence.factory_names.contains("OpenConnection"));
    assert!(evidence.factory_names.contains("CreateCommand"));
}

#[test]
fn reference_and_builder_mutations_do_not_prove_sql() {
    let calls = extract(include_str!(
        "../../../../../test-cases/csharp-npgsql/LoopMutations.cs"
    ))
    .unwrap();
    let texts: Vec<_> = calls.iter().map(|call| call.sql_text.as_deref()).collect();
    assert_eq!(texts.len(), 6);
    assert_eq!(texts[..4], [None; 4]);
    assert_eq!(texts[4..], [Some("SELECT 3 OFFSET 3"); 2]);
}

#[test]
fn conditional_executor_keeps_the_outer_call_range() {
    let source = "class C {\n  void M(Npgsql.NpgsqlCommand command) {\n    command?.ExecuteScalar();\n  }\n}\n";
    let calls = extract(source).unwrap();
    assert_eq!(calls.len(), 1);
    let start = source.find("command?.ExecuteScalar").unwrap() as u32;
    let end = start + "command?.ExecuteScalar()".len() as u32;
    assert_eq!(calls[0].execution_range, (start, end));
    assert_eq!(calls[0].callee, "ExecuteScalar");
    assert_eq!(calls[0].kind, EmbeddedSqlKind::Dynamic);
}
