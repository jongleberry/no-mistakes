import Courier
import PostgresNIO

// Extends the standard protocol, so `Error` keeps its meaning in this file.
extension Error {
    var isTimeout: Bool { false }
}

func swiftErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as Swift.Error {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send()
    }
}

func anySwiftErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as any Swift.Error {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send()
    }
}

func extendedErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as Error {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send()
    }
}

struct OrderStore {
    enum Error: Swift.Error {
        case missing
    }

    // `Error` is the enum above, so a query error gets past the inner `catch`.
    func nestedEnum(pool: PostgresClient) async throws {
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

    func nestedEnumTypeTest(pool: PostgresClient) async throws {
        do {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch is Error {
                conn.close()
                throw Error.missing
            }
            conn.close()
        } catch {
            try await Courier.send() // reported: external-call
        }
    }

    func nestedEnumOutsideClean(pool: PostgresClient) async throws {
        do {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as Error {
                conn.close()
                throw error
            }
            conn.close()
        } catch Error.missing {
            try await Courier.send()
        }
    }

    func qualifiedNextToEnumClean(pool: PostgresClient) async throws {
        do {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as Swift.Error {
                conn.close()
                throw error
            }
            conn.close()
        } catch {
            try await Courier.send()
        }
    }

    struct Lines {
        func enumOfOuterType(pool: PostgresClient) async throws {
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
    }
}

// Swift does not look in `OrderStore` from here, so this is the standard `Error`.
extension OrderStore.Lines {
    func extensionOfInnerTypeClean(pool: PostgresClient) async throws {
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

struct InvoiceStore {
    func enumInExtension(pool: PostgresClient) async throws {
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
}

extension InvoiceStore {
    enum Error: Swift.Error {
        case unpaid
    }
}

struct RefundStore {
    typealias Error = PSQLError

    func aliasOfOneType(pool: PostgresClient) async throws {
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
}

struct CouponStore {
    typealias Error = Swift.Error

    func aliasOfEveryErrorClean(pool: PostgresClient) async throws {
        do {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as Error {
                conn.close()
                throw error
            }
            conn.close()
        } catch is ValidationError {
            try await Courier.send()
        }
    }
}

func enumInFunction(pool: PostgresClient) async throws {
    enum Error: Swift.Error {
        case missing
    }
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
