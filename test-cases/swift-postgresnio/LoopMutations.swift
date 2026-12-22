import PostgresNIO

func rewrite(_ value: inout String) { value.append(" OFFSET 1") }

func appendText(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    for _ in 0..<2 {
        conn.query(sql)
        sql.append(" OFFSET 1")
        conn.query(sql)
    }
}

func insertText(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    while again() {
        conn.query(sql)
        sql.insert(" ", at: sql.startIndex)
        conn.query(sql)
    }
}

func removeText(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    repeat {
        conn.query(sql)
        sql.removeLast()
        conn.query(sql)
    } while again()
}

func replaceText(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    for _ in 0..<2 {
        conn.query(sql)
        sql.replaceSubrange(sql.startIndex..., with: "SELECT 2")
        conn.query(sql)
    }
}

func compound(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    while again() {
        conn.query(sql)
        sql += " OFFSET 1"
        conn.query(sql)
    }
}

func indirect(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    repeat {
        conn.query(sql)
        rewrite(&sql)
        conn.query(sql)
    } while again()
}

func closure(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    for _ in 0..<2 {
        conn.query(sql)
        let write = { sql.append(" OFFSET 1") }
        write()
        conn.query(sql)
    }
}

func nested(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    while again() {
        conn.query(sql)
        func write() { sql.append(" OFFSET 1") }
        write()
        conn.query(sql)
    }
}

func captured(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1"
    let write = { sql.append(" OFFSET 1") }
    repeat {
        conn.query(sql)
        write()
        conn.query(sql)
    } while again()
}

func readUpper(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1 OFFSET 1"
    for _ in 0..<2 {
        conn.query(sql)
        _ = sql.uppercased()
        conn.query(sql)
    }
}

func readContains(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1 OFFSET 1"
    while again() {
        conn.query(sql)
        _ = sql.contains("SELECT")
        conn.query(sql)
    }
}

func readCopy(conn: PostgresConnection, again: () -> Bool) {
    var sql = "SELECT 1 OFFSET 1"
    repeat {
        conn.query(sql)
        _ = sql.appending(" OFFSET 2")
        conn.query(sql)
    } while again()
}
