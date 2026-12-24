from psycopg2.pool import ThreadedConnectionPool


def load(pool: ThreadedConnectionPool):
    conn = pool.getconn()
    try:
        return conn.cursor()
    finally:
        pool.putconn(conn)
