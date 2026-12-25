import Courier
import PostgresNIO

// Code that nothing can judge, then a `defer` that releases: the outer handler holds nothing.
func handlerThenDefer(pool: PostgresClient, log: Logger) async throws {
    let conn = try await pool.leaseConnection()
    do {
        do {
            defer { conn.close() }
            do {
                try await conn.query("select 1")
            } catch {
                log.warning("failed")
            }
        }
        try await Audit.record()
    } catch is PSQLError {
        try await Courier.send()
    }
}

func loopThenDefer(pool: PostgresClient, items: [Int]) async throws {
    let conn = try await pool.leaseConnection()
    do {
        do {
            defer { conn.close() }
            for item in items {
            }
        }
        try await Audit.record()
    } catch is PSQLError {
        try await Courier.send()
    }
}
