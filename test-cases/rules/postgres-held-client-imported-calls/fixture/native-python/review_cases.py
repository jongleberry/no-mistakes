from psycopg_pool import ConnectionPool, AsyncConnectionPool
import asyncio
import asyncpg
import courier
import ledger


def helper_pos_only(pool: ConnectionPool, /):
    conn = pool.getconn()
    pool.putconn(conn)


async def helper_kw_only(*, pool: asyncpg.Pool):
    conn = await pool.acquire()
    await courier.send()
    await pool.release(conn)


def try_except_else_finally(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        conn.execute("select 1")
    except Exception:
        courier.send()
    else:
        courier.send()
    finally:
        pool.putconn(conn)


def psycopg_close_does_not_release(pool: ConnectionPool):
    conn = pool.getconn()
    conn.close()
    pool.getconn()


async def lexical_return_and_finally(p: asyncpg.Pool, q: asyncpg.Pool, stop: bool):
    c = await p.acquire()
    try:
        async with q.acquire() as inner:
            return
        await p.release(c)
    finally:
        await courier.send()


async def returning_branch_finally(p: asyncpg.Pool, stop: bool):
    c = await p.acquire()
    try:
        if stop:
            return
        await p.release(c)
    finally:
        await courier.send()


async def nested_kw_unawaited_and_return(pool: asyncpg.Pool):
    async with pool.acquire() as conn:
        await asyncio.gather(courier.send())
        ledger.audit(pool=pool)
        if await courier.should_send():
            return await pool.fetch("select 1")

    c2 = await pool.acquire()
    c2.close()
    pool.release(c2)
    await courier.send()
    await pool.release(c2)


def call_pos_only(pool: ConnectionPool):
    conn = pool.getconn()
    helper_pos_only(pool)
    pool.putconn(conn)


async def call_kw_only(pool: asyncpg.Pool):
    async with pool.acquire() as conn:
        await helper_kw_only(pool=pool)


def throw_between_acquire_and_release(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        conn.execute("select 1")
        pool.putconn(conn)
    except Exception:
        courier.send()


async def unawaited_async_putconn(pool: AsyncConnectionPool):
    conn = await pool.getconn()
    pool.putconn(conn)
    await courier.send()
    await pool.putconn(conn)


def nested_expr_forms(pool: ConnectionPool, flag: bool, items: list):
    conn = pool.getconn()
    if (not flag) or (flag and items == []):
        _ = [courier.send()] + (courier.send(),)
        _ = {courier.send()}
        _ = {"k": courier.send()}
        _ = items[0]
        _ = courier.send() if flag else 0
        if (val := courier.send()):
            _ = (*items, val)
    pool.putconn(conn)


