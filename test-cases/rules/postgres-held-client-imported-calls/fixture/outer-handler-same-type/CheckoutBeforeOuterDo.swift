import Courier
import PostgresNIO

// A checkout before the outer `do`, with an inner handler that releases.
func checkoutBeforeSameTypeClean(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    do {
        do {
            try await conn.query("select 1")
        } catch is PSQLError {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch is PSQLError {
        try await Courier.send()
    }
}

func checkoutBeforeEveryErrorClean(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    do {
        do {
            try await conn.query("select 1")
        } catch {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch {
        try await Courier.send()
    }
}

func checkoutBeforeOtherType(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    do {
        do {
            try await conn.query("select 1")
        } catch is PSQLError {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch is CancellationError {
        try await Courier.send() // reported: external-call
    }
}

func checkoutBeforeStatementBeforeInnerDo(pool: PostgresClient) async throws {
    let conn = try await pool.leaseConnection()
    do {
        try await conn.query("set local lock_timeout = 1")
        do {
            try await conn.query("select 1")
        } catch is PSQLError {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch is PSQLError {
        try await Courier.send() // reported: external-call
    }
}
