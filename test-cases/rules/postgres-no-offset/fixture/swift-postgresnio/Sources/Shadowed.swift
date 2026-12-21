import PostgresNIO

struct PostgresClient {
    func withConnection(_ body: (PostgresConnection) async throws -> Void) async throws {}
}

struct PostgresConnection {
    func query(_ sql: String, logger: Logger) async throws {}
}

func runShadowed(client: PostgresClient, logger: Logger) async throws {
    try await client.withConnection { conn in
        _ = try await conn.query("SELECT id FROM accounts LIMIT 10 OFFSET 10", logger: logger)
    }
}
