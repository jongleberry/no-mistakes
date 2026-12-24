"""A release that may not run leaves the connection held."""

import courier
from psycopg_pool import AsyncConnectionPool, ConnectionPool


def release_after_and(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    flag and pool.putconn(conn)
    courier.send()  # reported: external-call


def release_after_or(pool: ConnectionPool, keep: bool):
    conn = pool.getconn()
    keep or pool.putconn(conn)
    courier.send()  # reported: external-call


def release_in_one_arm(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    pool.putconn(conn) if flag else None
    courier.send()  # reported: external-call


def release_in_third_operand(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    flag and conn.closed and pool.putconn(conn)
    pool.execute("select 1")  # reported: held-pool-query


def release_as_first_operand_clean(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    pool.putconn(conn) or flag
    courier.send()


def release_in_both_arms_clean(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    pool.putconn(conn) if flag else pool.putconn(conn, close=True)
    courier.send()


def release_in_test_clean(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    "a" if pool.putconn(conn) else "b"
    courier.send()


def separate_arms_clean(pool: ConnectionPool, flag: bool):
    rows = pool.getconn() if flag else pool.execute("select 1")
    return rows


def guarded_by_the_connection_clean(pool: ConnectionPool, flag: bool):
    conn = None
    if flag:
        conn = pool.getconn()
    conn and pool.putconn(conn)
    courier.send()


def guarded_by_none_check_clean(pool: ConnectionPool, flag: bool):
    conn = None
    if flag:
        conn = pool.getconn()
    conn is None or pool.putconn(conn)
    courier.send()


def ternary_guard_clean(pool: ConnectionPool, flag: bool):
    conn = None
    if flag:
        conn = pool.getconn()
    pool.putconn(conn) if conn is not None else None
    courier.send()


def negated_ternary_guard_clean(pool: ConnectionPool, flag: bool):
    conn = None
    if flag:
        conn = pool.getconn()
    None if not conn else pool.putconn(conn)
    courier.send()


def guard_and_flag(pool: ConnectionPool, flag: bool):
    conn = pool.getconn()
    conn and flag and pool.putconn(conn)
    courier.send()  # reported: external-call


def guarded_by_another_name(pool: ConnectionPool, other):
    conn = pool.getconn()
    other and pool.putconn(conn)
    courier.send()  # reported: external-call


async def awaited_release_after_and(pool: AsyncConnectionPool, flag: bool):
    conn = await pool.getconn()
    flag and await pool.putconn(conn)
    await courier.send()  # reported: external-call


def conditional_values_clean(pool: ConnectionPool, name):
    with pool.connection() as conn:
        rows = conn.execute("select 1") if name else []
        found = name and conn.execute("select 2")
    courier.send()
    return rows, found
