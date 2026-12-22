import PostgresNIO

func immutable(conn: PostgresConnection) {
    let sql = "SELECT 1 OFFSET 1"
    print(sql.localizedCaseInsensitiveContains("SELECT"))
    conn.query(sql)
    let clean = "SELECT 2"
    print(clean.localizedCaseInsensitiveContains("SELECT"))
    conn.query(clean)
    var changing = "SELECT 3"
    changing.rewrite()
    conn.query(changing)
}

extension String {
    mutating func rewrite() { append(" OFFSET 3") }
}
