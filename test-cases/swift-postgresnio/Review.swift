import PostgresNIO

func reviewCases(cfg: PostgresClientConfiguration, logger: Logger, replacement: Any) async throws {
    let cache = makeCache(), db: PostgresConnection = openDatabase()
    _ = try await cache.query("SELECT 1 OFFSET 1", logger: logger)
    _ = try await db.query("SELECT 2 OFFSET 2", logger: logger)

    let client: PostgresClient = PostgresClient(configuration: cfg)
    let chained = try await client.makeFactory().prepare()
    _ = try await chained.query("SELECT 3 OFFSET 3", logger: logger)

    var conn: PostgresConnection = openDatabase()
    conn = reconnect()
    _ = try await conn.query("SELECT 4 OFFSET 4", logger: logger)

    var provenCast: PostgresConnection = openDatabase()
    provenCast = replacement as! PostgresConnection
    _ = try await provenCast.query("SELECT 5 OFFSET 5", logger: logger)

    var customCast: DatabaseClient = makeDatabaseClient()
    customCast = replacement as! DatabaseClient
    _ = try await customCast.query("SELECT 6 OFFSET 6", logger: logger)

    try await client.makeFactory().withConnection { conn in
        _ = try await conn.query("SELECT 7 OFFSET 7", logger: logger)
    }

    var rootedCustom: DatabaseClient = try await client.makeFactory().prepare()
    rootedCustom = makeDatabaseClient()
    _ = try await rootedCustom.query("SELECT 8 OFFSET 8", logger: logger)

    var rootedInferred = try await client.makeFactory().prepare()
    rootedInferred = makeDatabaseClient()
    _ = try await rootedInferred.query("SELECT 9 OFFSET 9", logger: logger)

    var inferredConn = provenCast
    inferredConn = replacement as! PostgresConnection
    _ = try await inferredConn.query("SELECT 10 OFFSET 10", logger: logger)

    var inferredFactoryConn = provenCast
    inferredFactoryConn = reconnect()
    _ = try await inferredFactoryConn.query("SELECT 11 OFFSET 11", logger: logger)

    var replacementTyped: DatabaseClient = replacement as! DatabaseClient
    replacementTyped = makeReplacementDatabaseClient()
    _ = try await replacementTyped.query("SELECT 12 OFFSET 12", logger: logger)

    var untouchedTyped: DatabaseClient = replacement as! DatabaseClient
    _ = try await untouchedTyped.simpleQuery("SELECT 13 OFFSET 13", logger: logger)
}
