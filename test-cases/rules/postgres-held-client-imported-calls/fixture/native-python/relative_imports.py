import psycopg
from .queue import make_pool, PoolType
from .logging import get_pool
from queue import Queue
import courier


async def relative_import_not_stdlib_non_pool(p: PoolType):
    pool = make_pool()
    async with pool.acquire():
        courier.send()

    other = get_pool()
    async with other.acquire():
        courier.send()

    conn = p.getconn()
    p.putconn(conn)


def absolute_stdlib_queue_stays_clean():
    q = Queue()
    q.getconn()
    courier.send()
