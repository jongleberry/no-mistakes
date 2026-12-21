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
}
