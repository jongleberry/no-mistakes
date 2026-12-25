from psycopg_pool import ConnectionPool
import courier


def ship(pool: ConnectionPool):
    with pool.connection() as conn:
        conn.execute("select 1")
        courier.send()
