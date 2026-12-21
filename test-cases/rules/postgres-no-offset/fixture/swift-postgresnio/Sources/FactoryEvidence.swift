import PostgresNIO

func factoryEvidence(seed: Int, client: PostgresClient) async throws {
    try await Cache().query("SELECT cache")
    try await makeSearchIndex().query("SELECT search")
    let cache = Cache()
    try await cache.query("SELECT cache alias")
    let index = makeSearchIndex()
    try await index.simpleQuery("SELECT search alias")
    let configured = makePostgresConnection()
    try await configured.query("SELECT 1")
    let typed: DatabaseClient = makeDatabaseClient()
    try await typed.simpleQuery("SELECT 2")
    let direct: PostgresConnection = try await connectDatabase()
    try await direct.query("SELECT \(seed)")
    let fromProven = client.makeFactory()
    try await fromProven.query("SELECT 3")
    try await makeSearchClient().withConnection { conn in
        try await conn.query("SELECT search closure")
    }
    try await makePostgresClient().withConnection { conn in
        try await conn.query("SELECT 4")
    }
}
