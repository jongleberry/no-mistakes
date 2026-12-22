import PostgresNIO

func driverConstruction(
    clientConfiguration: PostgresClient.Configuration,
    connectionConfiguration: PostgresConnection.Configuration,
    logger: Logger
) async throws {
    let client = PostgresClient(configuration: clientConfiguration)
    _ = try await client.query("SELECT id FROM accounts OFFSET 10", logger: logger)

    try await client.withConnection { conn in
        _ = try await conn.query("SELECT id FROM accounts OFFSET 20", logger: logger)
    }

    try await client.withTransaction(logger: logger) { tx in
        _ = try await tx.query("SELECT id FROM accounts OFFSET 30", logger: logger)
    }

    let direct = try await PostgresConnection.connect(
        configuration: connectionConfiguration,
        id: 1,
        logger: logger
    )
    _ = try await direct.query("SELECT id FROM accounts OFFSET 40", logger: logger)

    let annotated: PostgresConnection = try await openUnknownConnection()
    _ = try await annotated.query("SELECT id FROM accounts OFFSET 50", logger: logger)

    try await Cache().query("SELECT cache")
    try await makeSearchIndex().query("SELECT search")
    let cache = Cache()
    try await cache.query("SELECT cache alias")
    let index = makeSearchIndex()
    try await index.simpleQuery("SELECT search alias")
}
