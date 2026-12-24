from psycopg.rows import dict_row


def load(pool, order_id):
    conn = pool.getconn()
    try:
        return conn.cursor(row_factory=dict_row).execute("SELECT 1", [order_id])
    finally:
        pool.putconn(conn)
