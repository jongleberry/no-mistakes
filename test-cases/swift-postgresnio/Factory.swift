import PostgresNIO
import DatabaseFactory

func run() async throws {
    let conn = try await makeConnection()
    _ = try await conn.query("SELECT 1", logger: logger)
    _ = try await makeConnection().prepare().query("SELECT 2", logger: logger)
    try await makeConnection().withConnection { conn in
        _ = try await conn.query("SELECT 3", logger: logger)
    }
}
