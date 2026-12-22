import PostgresNIO
import Courier

let sharedClient: PostgresClient = PostgresClient(configuration: "postgres://example.invalid/shared")
let sharedCache: CacheClient = CacheClient()

final class OrderStore {
    let client: PostgresClient
    let cache: CacheClient

    func storedPropertyAndSelf() async throws {
        try await client.withConnection { conn in
            try await Courier.send()
            try await self.client.query("select 1")
        }
        try await Courier.send()
    }

    func nonPoolPropertyClean() async throws {
        try await cache.withConnection { _ in
            try await Courier.send()
        }
    }

    func reassignSelfClient(other: PostgresClient) async throws {
        let conn = try await self.client.leaseConnection()
        self.client = other
        try await self.client.query("select 1")
        try await client.query("select 2")
        try await conn.close()
    }
}

func topLevelClientAndFactory() async throws {
    try await sharedClient.withConnection { _ in
        try await Courier.send()
    }
    try await sharedCache.withConnection { _ in
        try await Courier.send()
    }

    let dynamicClient = makeClient()
    try await dynamicClient.withConnection { _ in
        try await Courier.send()
    }
}

func guardAndSwitchWhileHeld(pool: PostgresClient, ok: Bool, kind: Int, flag: Bool) async throws {
    let conn = try await pool.leaseConnection()
    guard ok else {
        try await conn.close()
        return
    }
    try await Courier.send()

    guard ok else {
        try await Courier.send()
        return
    }

    switch kind {
    case 1:
        try await Courier.send()
    default:
        break
    }

    repeat {
        try await Courier.send()
    } while flag

    try await conn.close()
}

func implicitReturnSend() async throws -> Int {
    try await Courier.send()
}

func callImplicitReturnHelper(pool: PostgresClient) async throws {
    try await pool.withConnection { _ in
        _ = try await implicitReturnSend()
    }
    _ = try await implicitReturnSend()
}
