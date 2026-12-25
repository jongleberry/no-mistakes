import Courier
import PostgresNIO

enum Error: Swift.Error {
    case missing
}

func enumOfFile(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as Error {
            conn.close()
            throw error
        }
        conn.close()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

struct AuditStore {
    // The nearest declaration decides, so `Error` is every error in here.
    typealias Error = Swift.Error

    func nearestAliasClean(pool: PostgresClient) async throws {
        do {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as Error {
                conn.close()
                throw error
            }
            conn.close()
        } catch {
            try await Courier.send()
        }
    }
}
