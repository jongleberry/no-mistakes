from psycopg_pool import ConnectionPool
import courier

exec_pool = ConnectionPool("postgres://example.invalid/exec")

with exec_pool.connection() as mod_conn:
    courier.send()


class ClassBodyExec:
    with exec_pool.connection() as cls_conn:
        courier.send()


def dynamic_receiver_with_driver():
    c1 = get_pool().getconn()
    exec_pool.putconn(c1)


async def dynamic_async_receiver_with_driver():
    c2 = await get_pool().acquire()
    await exec_pool.release(c2)


if __name__ == "__main__":
    with exec_pool.connection() as main_conn:
        courier.send()
