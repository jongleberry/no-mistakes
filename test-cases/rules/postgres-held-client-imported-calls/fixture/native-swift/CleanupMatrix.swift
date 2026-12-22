// Cleanup matrix, top-level source order, and parenthesized closures for Swift.
//
// | Form           | Way out        | Direct | Helper |
// |----------------|----------------|--------|--------|
// | defer          | fall-through   | tested | tested |
// | defer          | return / throw | tested | tested |
// | withConnection | return / throw | tested | tested |

import PostgresNIO
import Courier

let topOrderClient = PostgresClient(configuration: "postgres://example.invalid/top-order")
let topConn = try await topOrderClient.leaseConnection()
try await topConn.close()
let topRows = try await topOrderClient.query("select 1")

func afterTopLevelLeaseClean() async throws {
    try await topOrderClient.query("select 2")
}

func helperDeferReturnClean(a: PostgresClient, b: PostgresClient, flag: Bool) async throws {
    do {
        let conn = try await a.leaseConnection()
        defer { conn.close() }
        if flag {
            return
        }
    }
    try await b.query("select 1")
}

func helperScopedReturnClean(a: PostgresClient, b: PostgresClient) async throws {
    try await a.withConnection { _ in
        return
    }
    try await b.query("select 1")
}

func parenthesizedClosuresAndCleanup(pool: PostgresClient, flag: Bool) async throws {
    try await pool.withConnection({ conn in
        try await conn.query("select 1")
        try await Courier.send()
    })

    try await pool.withConnection(body: { _ in
        try await Courier.send()
    })

    try await pool.withTransaction({ _ in
        try await Courier.send()
    })

    try await pool.withTransaction(body: { _ in
        try await Courier.send()
    })

    // Clean twins after scoped closures & helper cleanups.
    try await Courier.send()
    try await helperDeferReturnClean(a: pool, b: pool, flag: flag)
    try await helperScopedReturnClean(a: pool, b: pool)
}
