import PostgresNIO

func runQueries(
    client: PostgresClient,
    unknownClient: CustomClient,
    unknownConn: CustomConn,
    page: Int,
    logger: Logger
) async throws {
    try await client.withConnection { conn in
        _ = try await conn.query("SELECT * FROM accounts LIMIT 10", logger: logger)
        _ = try await conn.query("SELECT id FROM accounts", logger: logger)
        _ = try await conn.simpleQuery("""
            SELECT id
            FROM accounts
            LIMIT 10
            OFFSET 20
            """)
        _ = try await conn.query("SELECT id FROM accounts LIMIT 10 OFFSET \(page)", logger: logger)
        _ = try await conn.execute("SELECT id FROM accounts LIMIT 10 OFFSET 25", logger: logger)
    }

    try await client.withTransaction { tx in
        _ = try await tx.query("SELECT id FROM accounts LIMIT 10 OFFSET 5", logger: logger)
        _ = try await tx.query(
            "SELECT id FROM accounts WHERE LOWER(id::text) = 'abc' LIMIT 1",
            logger: logger
        )
    }

    try await client.withConnection {
        _ = try await $0.query(
            PostgresQuery(unsafeSQL: "SELECT id FROM accounts LIMIT 10 OFFSET 30"),
            logger: logger
        )
    }

    try await unknownClient.withConnection { conn in
        _ = try await conn.query("SELECT id FROM accounts LIMIT 10 OFFSET 40", logger: logger)
    }

    try await client.withConnection { conn in
        let conn = unknownConn
        _ = try await conn.query("SELECT id FROM accounts LIMIT 10 OFFSET 50", logger: logger)
    }

    let alias = unknownConn
    _ = try await alias.query("SELECT id FROM accounts LIMIT 10 OFFSET 60", logger: logger)

    let direct = try await PostgresConnection.connect(configuration: cfg, id: 1, logger: logger)
    var mutableConn = direct
    mutableConn = unknownConn
    _ = try await mutableConn.query("SELECT id FROM accounts LIMIT 10 OFFSET 70", logger: logger)
}
