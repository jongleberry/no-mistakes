import PostgresNIO
import Courier
import Ledger

func reserve(pool: PostgresClient) async throws {
    try await pool.withConnection { conn in
        try await conn.query("select 1")
    }
}

func sameAndDistinct(primary: PostgresClient, other: PostgresClient) async throws {
    try await primary.withConnection { conn in
        try await conn.query("select 1")
        try await other.query("select 2")
        try await primary.query("select 3")
        try await Courier.send()
    }
    try await Courier.send()
    try await primary.query("select 4")
}

func equalDsnDistinctPools() async throws {
    let first = PostgresClient(configuration: "postgres://example.invalid/orders")
    let second = PostgresClient(configuration: "postgres://example.invalid/orders")
    try await first.withConnection { conn in
        try await second.query("select 1")
    }
}

func oneArmAndAmbiguousRelease(pool: PostgresClient, other: PostgresClient, flag: Bool) async throws {
    let conn = try await pool.leaseConnection()
    if flag {
        try await conn.close()
    }
    try await Courier.send()

    let c1 = try await pool.leaseConnection()
    let c2 = try await other.leaseConnection()
    var target = c1
    if flag {
        target = c2
    }
    try await target.close()
    try await pool.query("select 1")
}

func deferredCleanup(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    defer {
        conn.close()
    }
    try await Courier.send()
}

func helperAliasAndUncertain(pool: PostgresClient, other: PostgresClient) async throws {
    try await pool.withConnection { conn in
        let alias = reserve
        try await alias(pool: other)
        try await alias(pool: pool)
        try await Ledger.audit(pool: pool)
        let opaque: PostgresClient = Ledger.loadPool()
        try await opaque.query("select 1")
    }
}

func notify(client: Courier.Client) async throws {
    try await client.send()
}

func branchesAndLoops(pool: PostgresClient, client: Courier.Client, flag: Bool) async throws {
    let conn = try await pool.leaseConnection()
    if flag {
        try await conn.close()
        return
    } else {
        try await conn.close()
    }
    try await Courier.send()

    let c2 = try await pool.leaseConnection()
    while flag {
        try await c2.close()
    }
    try await notify(client: client)
    do {
        defer {
            c2.close()
        }
    }
    try await Courier.send()
}
