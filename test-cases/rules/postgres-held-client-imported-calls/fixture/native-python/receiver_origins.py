"""Receiver-origin matrix for Python held-client analysis.

| Origin                | Example                                         | Expected     |
|-----------------------|-------------------------------------------------|--------------|
| Typed parameter       | asyncpg.Pool / "asyncpg.Pool" / asyncpg.pool.Pool / Optional / Union | proven pool (external-call) |
| Field (__init__/async)| self.pool = pool / self.pool = await create_pool | proven pool (external-call) |
| Constructor           | await asyncpg.create_pool(dsn)                  | proven pool (external-call) |
| Proven non-pool       | mod_lock = asyncio.Lock() / conn.cursor()       | clean        |
| Factory               | other = get_pool(); other.execute(...)          | unanalyzable |
| Import                | from db import imported_pool / db.pool (module_pools.py) | unanalyzable |
| Interface / Any / Alias | Any / PoolProtocol / PoolAlias                | unanalyzable |
| Untyped               | def f(pool):                                    | unanalyzable |
| Same-named non-driver | fake_driver.py (from fake_pg import ConnectionPool) | unanalyzable |
"""

import asyncio
from typing import Any, Optional, Protocol
import asyncpg
from psycopg_pool import ConnectionPool
import courier

mod_lock = asyncio.Lock()

PoolAlias = asyncpg.Pool


class PoolProtocol(Protocol):
    async def acquire(self): ...


async def module_level_lock_clean():
    await mod_lock.acquire()
    courier.send()


async def typed_param_variants(
    p_direct: asyncpg.Pool,
    p_quoted: "asyncpg.Pool",
    p_deep: asyncpg.pool.Pool,
    p_opt: Optional[ConnectionPool],
    p_union: ConnectionPool | None,
):
    c1 = await p_direct.acquire()
    courier.send()
    await p_direct.release(c1)

    c2 = await p_quoted.acquire()
    courier.send()
    await p_quoted.release(c2)

    c3 = await p_deep.acquire()
    courier.send()
    await p_deep.release(c3)

    with p_opt.connection() as c4:
        courier.send()

    with p_union.connection() as c5:
        courier.send()


class ParamStoredStore:
    def __init__(self, pool: asyncpg.Pool):
        self.pool = pool

    async def use_stored_pool(self):
        conn = await self.pool.acquire()
        courier.send()
        await self.pool.release(conn)


class AsyncConnectStore:
    def __init__(self):
        self.pool = None

    async def connect(self, dsn: str):
        self.pool = await asyncpg.create_pool(dsn)

    async def use_connected_pool(self):
        conn = await self.pool.acquire()
        courier.send()
        await self.pool.release(conn)


async def constructor_origin(dsn: str):
    pool = await asyncpg.create_pool(dsn)
    conn = await pool.acquire()
    courier.send()
    await pool.release(conn)


def cursor_clean_and_uncertain_query_while_held(pool: ConnectionPool):
    with pool.connection() as conn:
        with conn.cursor() as cur:
            cur.execute("select 1")
        other = get_pool()
        other.execute("select 1")


async def uncertain_annotations_and_untyped(
    p_any: Any,
    p_proto: PoolProtocol,
    p_alias: PoolAlias,
    p_untyped,
):
    await p_any.acquire()
    await p_proto.acquire()
    await p_alias.acquire()
    await p_untyped.acquire()
