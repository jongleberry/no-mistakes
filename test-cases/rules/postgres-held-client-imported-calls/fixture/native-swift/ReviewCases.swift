import PostgresNIO
import Courier

func catchNestedControlAndReturn(pool: PostgresClient, flag: Bool) async throws -> Int {
    let conn = try await pool.leaseConnection()
    do {
        try await conn.query("select 1")
    } catch {
        try await Courier.send()
    }
    sink(try await Courier.send())
    if try await Courier.shouldSend() {
    }
    if flag {
        return try await Courier.send()
    }
    try await conn.close()
    return 0
}

func forLoopCoverage(pool: PostgresClient, items: [Int]) async throws {
    let conn = try await pool.leaseConnection()
    for _ in items {
        try await Courier.send()
    }
    try await conn.close()
}
