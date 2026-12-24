// Deferred bodies run last-in, first-out when their scope exits.
import PostgresNIO
import Courier

func deferredCallBeforeRelease(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    defer { conn.close() }
    defer { Courier.flush() } // reported: external-call
    try await conn.query("select 1")
}

func deferredCallAfterReleaseClean(pool: PostgresClient) async throws {
    defer { Courier.flush() }
    let conn = try await pool.leaseConnection()
    defer { conn.close() }
    try await conn.query("select 1")
}

func oneDeferredBodyInOrder(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    defer {
        Courier.flush() // reported: external-call
        conn.close()
    }
    try await conn.query("select 1")
}

func oneDeferredBodyReleasesFirstClean(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    defer {
        conn.close()
        Courier.flush()
    }
    try await conn.query("select 1")
}

func deferredConditionalRelease(pool: PostgresClient, keep: Bool) async throws {
    do {
        let conn = try await pool.leaseConnection()
        defer {
            if !keep {
                conn.close()
            }
        }
        try await conn.query("select 1")
    }
    try await Courier.send() // reported: external-call
}

func deferredCallInErrorPath(pool: PostgresClient) async throws {
    defer { Courier.flush() } // reported: external-call
    let conn = try await pool.leaseConnection()
    try await conn.query("select 1")
    try await conn.close()
}

func deferredCallInBranchScopeClean(pool: PostgresClient, flag: Bool) async throws {
    if flag {
        defer { Courier.flush() }
        print("traced")
    }
    let conn = try await pool.leaseConnection()
    try await conn.query("select 1")
}

func deferredCallInGuard(pool: PostgresClient, flag: Bool) async throws {
    let conn = try await pool.leaseConnection()
    defer { conn.close() }
    guard flag else {
        defer { Courier.flush() } // reported: external-call
        return
    }
    try await conn.query("select 1")
}

func deferredCallsOnUndeclaredTypesClean(pool: PostgresClient, audit: AuditLog, limiter: Limiter) async throws {
    defer { limiter.leaseConnection() }
    let conn = try await pool.leaseConnection()
    defer { conn.close() }
    defer { audit.query("done") }
    try await conn.query("select 1")
}

func returnInsideLoopClean(pool: PostgresClient, ids: [Int]) async throws {
    for id in ids {
        let conn = try await pool.leaseConnection()
        defer { conn.close() }
        if id == 1 { return }
        try await conn.query("select 1")
    }
    try await Courier.send()
}

func closesUnderConditionClean(pool: PostgresClient, keep: Bool) async throws {
    defer { Courier.flush() }
    let conn = try await pool.leaseConnection()
    defer { if !keep { conn.close() } }
    try await conn.query("select 1")
}

func helperCleansUpClean(pool: PostgresClient) async throws {
    defer { Courier.flush() }
    let conn = try await pool.leaseConnection()
    defer { cleanup(conn) }
    try await conn.query("select 1")
}

func methodCleansUpClean(pool: PostgresClient, cleaner: Cleaner) async throws {
    defer { Courier.flush() }
    let conn = try await pool.leaseConnection()
    defer { cleaner.release(connection: conn) }
    try await conn.query("select 1")
}

func optionalLeaseClean(pool: PostgresClient) async throws {
    defer { Courier.flush() }
    guard let conn = try? await pool.leaseConnection() else { return }
    defer { conn.close() }
}

func helperOutsideDefer(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    cleanup(conn)
    try await Courier.send() // reported: external-call
}
