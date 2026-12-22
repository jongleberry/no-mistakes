import PostgresNIO

func run(conn: PostgresConnection, clients: [MetricsClient]) {
    for conn in clients {
        conn.query("SELECT 1 OFFSET 1")
    }
    conn.query("SELECT 2 OFFSET 2")
    conn.query("SELECT 3")
}

func texts(conn: PostgresConnection, queries: [String]) {
    let sql = "SELECT 4 OFFSET 4"
    for var sql in queries {
        conn.query(sql)
        sql = "SELECT 5"
        conn.query(sql)
    }
    conn.query(sql)
}
