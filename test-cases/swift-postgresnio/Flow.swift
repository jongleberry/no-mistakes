import PostgresNIO

func run(conn: PostgresConnection, flag: Bool, clients: [MetricsClient]) {
    if flag {
        for conn in clients { conn.query("SELECT 1 OFFSET 1") }
    } else {
        conn.query("SELECT 2")
    }
    switch flag {
    case true: conn.query("SELECT 3 OFFSET 1")
    default: conn.query("SELECT 4")
    }
    let value = flag ? conn.query("SELECT 5 OFFSET 1") : conn.query("SELECT 6")
    while flag { conn.query("SELECT 7 OFFSET 1") }
    repeat { conn.query("SELECT 8") } while flag
    do { try conn.query("SELECT 9 OFFSET 1") }
    catch { conn.query("SELECT 10") }
    for (_, conn) in clients.enumerated() {
        conn.query("SELECT 11 OFFSET 1")
    }
    conn.query("SELECT 12 OFFSET 1")
}

enum Part { case sql(String) }
func mutations(conn: PostgresConnection, parts: [Part]) {
    var sql = "SELECT 1"
    sql.append(" OFFSET 1")
    conn.query(sql)
    sql = "SELECT 2 OFFSET 2"
    sql += " LIMIT 2"
    conn.query(sql)
    sql = "SELECT 3 OFFSET 3"
    conn.query(sql)
    for case .sql(let text) in parts {
        sql = text
    }
    conn.query(sql)
}
