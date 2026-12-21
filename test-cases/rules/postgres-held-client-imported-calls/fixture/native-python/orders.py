from psycopg_pool import ConnectionPool, AsyncConnectionPool
import asyncpg
import courier
from courier import send as send_direct
import ledger


def reserve(pool: ConnectionPool):
    with pool.connection() as second:
        second.execute("select 1")


def same_and_distinct(primary: ConnectionPool, other: ConnectionPool):
    with primary.connection() as conn:
        conn.execute("select 1")
        with other.connection() as other_conn:
            other_conn.execute("select 2")
        with primary.connection() as nested:
            nested.execute("select 3")
        courier.send()
    courier.send()


def equal_dsn_distinct_pools():
    first = ConnectionPool("postgres://example.invalid/orders")
    second = ConnectionPool("postgres://example.invalid/orders")
    with first.connection() as conn:
        with second.connection() as other:
            other.execute("select 1")


def one_arm_and_ambiguous_release(pool: ConnectionPool, other: ConnectionPool, flag: bool):
    conn = pool.getconn()
    if flag:
        pool.putconn(conn)
    courier.send()

    c1 = pool.getconn()
    c2 = other.getconn()
    target = c1
    if flag:
        target = c2
    pool.putconn(target)
    pool.getconn()


def try_finally_cleanup(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        conn.execute("select 1")
    finally:
        pool.putconn(conn)
    courier.send()


def wrong_pool_release(pool: ConnectionPool, other: ConnectionPool):
    conn = pool.getconn()
    other.putconn(conn)
    courier.send()


async def async_helper_alias_and_uncertain(pool: AsyncConnectionPool, other: AsyncConnectionPool):
    async with pool.connection() as conn:
        alias = reserve
        alias(other)
        alias(pool)
        ledger.audit(pool)
        opaque: ConnectionPool = ledger.load_pool()
        opaque.getconn()


class OrderRepo:
    async def branches_and_loops(self, pool: asyncpg.Pool, flag: bool, items: list):
        created = await asyncpg.create_pool("postgres://example.invalid/orders")
        c0 = await created.acquire()
        await created.release(c0)

        conn = await pool.acquire()
        if flag:
            await conn.close()
            return
        elif items:
            await conn.close()
        else:
            await conn.close()
        send_direct()

        c2 = await pool.acquire()
        for _ in items:
            await pool.release(c2)
        while flag:
            await pool.release(c2)
        try:
            send_direct()
            await pool.fetch("select 1")
        except Exception:
            pass
        with ledger.span():
            pass
        await pool.release(c2)
        send_direct()
