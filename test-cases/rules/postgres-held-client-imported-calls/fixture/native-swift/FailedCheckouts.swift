// A handler starts without a connection when the checkout is what failed.
import PostgresNIO
import Courier

func failedLeaseThenCloseClean(pool: PostgresClient) async throws {
    let conn: PostgresConnection
    do {
        conn = try await pool.leaseConnection()
    } catch {
        try await Courier.send()
        throw error
    }
    try await conn.close()
}

func failedLeaseReturnedClean(pool: PostgresClient) async throws -> PostgresConnection {
    do {
        let conn = try await pool.leaseConnection()
        return conn
    } catch {
        try await Courier.send()
        throw error
    }
}

func throwsAfterLease(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        throw OrderError.missing(conn)
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func awaitsTaskAfterLease(pool: PostgresClient, task: Task<Int, Error>) async throws {
    do {
        let conn = try await pool.leaseConnection()
        let total = try await task.value
        print(total)
        conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func awaitsTaskBeforeLeaseClean(pool: PostgresClient, task: Task<Int, Error>) async throws {
    do {
        let total = try await task.value
        let conn = try await pool.leaseConnection()
        print(total)
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func readsRowsAfterLease(pool: PostgresClient, rows: PostgresRowSequence) async throws {
    do {
        let conn = try await pool.leaseConnection()
        for try await row in rows {
            print(row)
        }
        conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func readsPlainRowsAfterLeaseClean(pool: PostgresClient, rows: [Int]) async throws {
    do {
        let conn = try await pool.leaseConnection()
        for row in rows {
            print(row)
        }
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func queriesOnLease(pool: PostgresClient) async throws {
    do {
        try await pool.leaseConnection().query("select 1")
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func closesThroughFutureClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        try await conn.close().get()
    } catch {
        try await Courier.send()
    }
}

func queriesThroughFuture(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        try await conn.query("select 1").get()
        try await conn.close().get()
    } catch {
        try await Courier.send() // reported: external-call
    }
}
