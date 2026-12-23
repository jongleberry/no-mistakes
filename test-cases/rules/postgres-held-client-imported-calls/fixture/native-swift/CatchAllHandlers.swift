import Courier
import PostgresNIO

// A handler that takes every error and releases leaves nothing held for an outer handler.
func catchLetClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send()
    }
}

func catchVarClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch var error {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send()
    }
}

func catchWildcardClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch _ {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send()
    }
}

func bareCatchClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send()
    }
}

func catchLetAsType(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as OrderError {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func catchLetWhere(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error where isTransient(error) {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func catchIsType(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch is OrderError {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func catchCase(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch OrderError.failed {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch {
        try await Courier.send() // reported: external-call
    }
}
