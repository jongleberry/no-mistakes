// An error partway through a nested block skips the release that follows it.
import PostgresNIO
import Courier

func closeSkippedByFailedQuery(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        try await conn.query("select 1")
        try await conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func deferredCloseClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        defer { conn.close() }
        try await conn.query("select 1")
    } catch {
        try await Courier.send()
    }
}

func closeSkippedInsideBranch(pool: PostgresClient, flag: Bool) async throws {
    do {
        if flag {
            let conn = try await pool.leaseConnection()
            try await conn.query("select 1")
            try await conn.close()
        }
    } catch {
        try await pool.query("select 2") // reported: held-pool-query
    }
}

func deferredCloseInsideBranchClean(pool: PostgresClient, flag: Bool) async throws {
    do {
        if flag {
            let conn = try await pool.leaseConnection()
            defer { conn.close() }
            try await conn.query("select 1")
        }
        try await Courier.send()
    } catch {
        try await pool.query("select 2")
    }
}

func closeSkippedInsideLoop(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            try await conn.query("select 1")
            try await conn.close()
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func deferredCloseInsideLoopClean(pool: PostgresClient, ids: [Int]) async throws {
    for _ in ids {
        let conn = try await pool.leaseConnection()
        defer { conn.close() }
        try await conn.query("select 1")
    }
    try await Courier.send()
}

func failedLeaseClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func onlyThrowingCallsLeaveClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        print("leased")
        let rows = try? await conn.query("select 1")
        print(rows)
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func scopedConnectionClean(pool: PostgresClient) async throws {
    do {
        try await pool.withConnection { conn in
            try await conn.query("select 1")
        }
    } catch {
        try await Courier.send()
    }
}

func innerCatchClosesClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch {
            try await conn.close()
            throw error
        }
        try await conn.close()
    } catch {
        try await Courier.send()
    }
}

func innerCatchMatchesOneError(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch is CancellationError {
            print("cancelled")
        }
        conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func innerCatchHandlesEveryErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch {
            print(error)
        }
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func handlerClosesOptionalClean(pool: PostgresClient) async throws {
    var conn: PostgresConnection?
    do {
        conn = try await pool.leaseConnection()
        try await conn?.query("select 1")
        try await conn?.close()
    } catch {
        try await conn?.close()
        try await Courier.send()
    }
}

func returnsInsideDoClean(pool: PostgresClient) async throws -> Int {
    do {
        let conn = try await pool.leaseConnection()
        defer { conn.close() }
        return try await count(conn)
    } catch {
        try await Courier.send()
        throw error
    }
}

func returnsWithoutClosing(pool: PostgresClient) async throws -> Int {
    do {
        let conn = try await pool.leaseConnection()
        return try await count(conn)
    } catch {
        try await Courier.send() // reported: external-call
        throw error
    }
}

func forcedTryClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        try! await conn.query("select 1")
        try await conn.close()
    } catch {
        try await Courier.send()
    }
}

func closeSkippedInsideSwitch(pool: PostgresClient, step: Int) async throws {
    do {
        switch step {
        case 1:
            let conn = try await pool.leaseConnection()
            try await conn.query("select 1")
            try await conn.close()
        default:
            break
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func throwBeforeClose(pool: PostgresClient, flag: Bool) async throws {
    do {
        let conn = try await pool.leaseConnection()
        if flag { throw OrderError.missing }
        try await conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}
