from psycopg_pool import ConnectionPool
import courier


def for_else_external_and_reacquire(pool: ConnectionPool, items: list):
    conn = pool.getconn()
    for item in items:
        if item:
            break
    else:
        courier.send()
        pool.getconn()
    pool.putconn(conn)


def while_else_external(pool: ConnectionPool, flag: bool):
    with pool.connection() as conn:
        while flag:
            conn.execute("select 1")
            break
        else:
            courier.send()


def for_else_only_release_stays_held(pool: ConnectionPool, items: list):
    conn = pool.getconn()
    for item in items:
        if item:
            break
    else:
        pool.putconn(conn)
    courier.send()


def for_else_return_keeps_after_reachable(pool: ConnectionPool, items: list):
    conn = pool.getconn()
    for item in items:
        if item:
            break
    else:
        pool.putconn(conn)
        return
    courier.send()
    pool.putconn(conn)


def for_else_clean_after_release(pool: ConnectionPool, items: list):
    conn = pool.getconn()
    pool.putconn(conn)
    for item in items:
        pass
    else:
        courier.send()
