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

func throwsToOwnHandlerClean(pool: PostgresClient, ready: Bool) async throws {
    defer { Courier.flush() }
    let conn = try await pool.leaseConnection()
    do {
        guard ready else { throw OrderError.failed }
        try await conn.query("select 1")
    } catch {
        conn.close()
        throw error
    }
    conn.close()
}

func throwsToHandlerThatKeepsIt(pool: PostgresClient, ready: Bool) async throws {
    defer { Courier.flush() } // reported: external-call
    let conn = try await pool.leaseConnection()
    do {
        guard ready else { throw OrderError.failed }
    } catch {
        throw error
    }
    conn.close()
}

func throwsInsideClosure(pool: PostgresClient, stream: OrderStream) async throws {
    let conn = try await pool.leaseConnection()
    do {
        stream.onFailure { throw OrderError.failed }
        try await Courier.send() // reported: external-call
    } catch {
        print(error)
    }
    conn.close()
}

func sameTypeClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as PSQLError {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch is PSQLError {
        try await Courier.send()
    }
}

func sameCaseThenEveryError(pool: PostgresClient, ids: [Int]) async throws {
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
    } catch OrderError.failed {
        try await Courier.send()
    } catch {
        try await Courier.send() // reported: external-call
    }
}

func innerWhereClause(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as PSQLError where error.isRetryable {
                conn.close()
                throw OrderError.failed
            }
            conn.close()
        }
    } catch let error as PSQLError {
        try await Courier.send() // reported: external-call
    }
}

func otherTypeOutside(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as PSQLError {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send() // reported: external-call
    }
}

func sameTypeOutsideClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as PSQLError {
            conn.close()
            throw error
        }
        conn.close()
    } catch is PSQLError {
        try await Courier.send()
    }
}

func otherTypeAfterDeferredCloseClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        defer { conn.close() }
        do {
            try await conn.query("select 1")
        } catch let error as PSQLError {
            throw OrderError.failed
        }
    } catch is ValidationError {
        try await Courier.send()
    }
}

func otherTypeInLoopClean(pool: PostgresClient, ids: [Int]) async throws {
    do {
        for _ in ids {
            let conn = try await pool.leaseConnection()
            do {
                try await conn.query("select 1")
            } catch let error as PSQLError {
                conn.close()
                throw error
            }
            conn.close()
        }
    } catch is ValidationError {
        try await Courier.send()
    }
}

func caseOfTakenTypeClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as OrderError {
            conn.close()
            throw error
        }
        conn.close()
    } catch OrderError.failed {
        try await Courier.send()
    }
}

func sameCaseOtherPayloadNameClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch OrderError.failed(let reason) {
            conn.close()
            throw OrderError.failed(reason)
        }
        conn.close()
    } catch OrderError.failed(let message) {
        try await Courier.send()
    }
}

func sameCaseLeadingLetClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let OrderError.failed(reason) {
            conn.close()
            throw OrderError.failed(reason)
        }
        conn.close()
    } catch OrderError.failed(404) {
        try await Courier.send()
    }
}

func everyErrorAsNSErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as NSError {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send()
    }
}

func typeOfTakenCase(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch OrderError.failed {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch is OrderError {
        try await Courier.send() // reported: external-call
    }
}

func caseWithTestedPayload(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch OrderError.failed(404) {
            conn.close()
            throw OrderError.failed(404)
        }
        conn.close()
    } catch OrderError.failed(let code) {
        try await Courier.send() // reported: external-call
    }
}

func typeNestedInTakenType(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as Shop {
            conn.close()
            throw error
        }
        conn.close()
    } catch is Shop.OrderError {
        try await Courier.send() // reported: external-call
    }
}

func wrappedError(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as PSQLError {
            conn.close()
            throw OrderError.failed
        }
        conn.close()
    } catch OrderError.failed {
        try await Courier.send() // reported: external-call
    }
}

func everyErrorAsErrorClean(pool: PostgresClient) async throws {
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

func everyErrorAsAnyErrorClean(pool: PostgresClient) async throws {
    do {
        let conn = try await pool.leaseConnection()
        do {
            try await conn.query("select 1")
        } catch let error as any Error {
            conn.close()
            throw error
        }
        conn.close()
    } catch is ValidationError {
        try await Courier.send()
    }
}
