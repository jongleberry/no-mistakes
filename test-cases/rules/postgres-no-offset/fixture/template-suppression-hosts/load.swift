import PostgresNIO

func load(conn: PostgresConnection) {
    conn.query("SELECT id FROM orders OFFSET 1 -- no-mistakes-disable-line postgres-no-offset")
    // no-mistakes-disable-next-line postgres-no-offset
    conn.query("SELECT id FROM orders OFFSET 1")
}
