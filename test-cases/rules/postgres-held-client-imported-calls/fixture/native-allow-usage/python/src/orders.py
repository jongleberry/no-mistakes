from psycopg_pool import ConnectionPool
import courier
import ledger


def ship(pool: ConnectionPool):
    with pool.connection() as conn:
        conn.execute("select 1")
        courier.send()


def record(pool: ConnectionPool):
    with pool.connection() as conn:
        conn.execute("select 1")
        ledger.write(pool)
