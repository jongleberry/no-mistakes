import LocalDatabase

func run(client: PostgresNIO.PostgresClient, db: Database) async throws {
    try await shared.query("SELECT 1")
    try await db.connection.query("SELECT 2")
    try await factory().execute("SELECT 3")
    try await client.query("SELECT 4")
    try await db.withConnection { conn in
        try await conn.simpleQuery("SELECT 5")
    }
    var alias = shared
    alias = db.connection
    try await alias.query("SELECT 6")
    cache[shared.query("SELECT 7")] = 1
    query("SELECT 8")
    let first = shared.query("SELECT 9"), second = shared.query("SELECT 10")
}
func defaultValue(value: Int = shared.query("SELECT 11")) {}
