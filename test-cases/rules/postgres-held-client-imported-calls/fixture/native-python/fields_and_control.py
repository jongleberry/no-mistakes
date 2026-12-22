import asyncio
from psycopg_pool import ConnectionPool
import courier
import courier.http
from courier import client as courier_client


class TypedOrderStore:
    pool: ConnectionPool
    lock: asyncio.Lock

    async def field_held_pool(self):
        with self.pool.connection() as conn:
            courier.send()
            second = self.pool.getconn()
            self.pool.putconn(second)
        courier.send()

    async def non_pool_field_clean(self):
        await self.lock.acquire()
        courier.send()


class InitOrderStore:
    def __init__(self, dsn: str, typed_pool: ConnectionPool):
        self.pool = ConnectionPool(dsn)
        self.lock = asyncio.Lock()
        self.typed: ConnectionPool = typed_pool

    async def init_fields_and_clean(self):
        with self.pool.connection() as conn:
            courier.send()
        await self.lock.acquire()
        courier.send()


class UntypedOrderStore:
    def untyped_self_pool(self):
        conn = self.pool.getconn()
        courier.send()
        self.pool.putconn(conn)
        courier.send()


async def unannotated_factory_pool():
    pool = await get_pool()
    conn = await pool.acquire()
    courier.send()
    second = await pool.acquire()
    await pool.release(second)
    await pool.release(conn)
    courier.send()


async def non_pool_lock_clean():
    lock = asyncio.Lock()
    await lock.acquire()
    courier.send()


def match_while_held(pool: ConnectionPool, kind: str):
    with pool.connection() as conn:
        match kind:
            case "notify":
                courier.send()
            case _:
                conn.execute("select 1")


def with_stmts_and_imports(pool: ConnectionPool, other: ConnectionPool, items: list, total: int):
    with pool.connection() as conn:
        with courier.span():
            pass
        total += courier.send()
        assert courier.send(), "ok"
        courier.http.send()
        courier_client.send()
        _ = [courier.send() for _ in items]
        _ = f"{courier.send()}"
        with other.connection(timeout=courier.send()):
            pass
    courier.http.send()
    courier_client.send()

    with get_pool().connection():
        pass


class DeepSelfStore:
    def nested_self_pool(self):
        with self.db.pool.connection():
            courier.send()
        courier.send()


def assert_message_release_is_conditional(pool: ConnectionPool, healthy: bool):
    conn = pool.getconn()
    assert healthy, pool.putconn(conn)
    courier.send()
    pool.putconn(conn)
    courier.send()
