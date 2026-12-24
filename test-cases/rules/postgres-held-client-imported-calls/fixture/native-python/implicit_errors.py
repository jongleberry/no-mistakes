"""What can fail without a call, between a checkout and its release."""

import courier
from psycopg_pool import AsyncConnectionPool, ConnectionPool


def yielded_connection(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        yield conn
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def yielded_connection_in_loop(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            yield conn
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def yielded_from(pool: ConnectionPool, rows):
    try:
        conn = pool.getconn()
        yield from rows
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


async def awaited_task(pool: AsyncConnectionPool, task):
    try:
        conn = await pool.getconn()
        await task
        await pool.putconn(conn)
    except Exception:
        await courier.send()  # reported: external-call


async def awaited_task_with_result(pool: AsyncConnectionPool, task):
    try:
        conn = await pool.getconn()
        rows = await task
        await pool.putconn(conn)
    except Exception:
        await courier.send()  # reported: external-call


def asserted_state(pool: ConnectionPool, ready: bool):
    try:
        conn = pool.getconn()
        assert ready, "not ready"
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def subscript_update(pool: ConnectionPool, totals: dict):
    try:
        conn = pool.getconn()
        totals["orders"] += 1
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def subscript_in_condition(pool: ConnectionPool, flags: dict):
    try:
        conn = pool.getconn()
        if flags["slow"]:
            pass
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def yielded_connection_clean(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            yield conn
        finally:
            pool.putconn(conn)
    except Exception:
        courier.send()


async def awaited_task_clean(pool: AsyncConnectionPool, task):
    try:
        conn = await pool.getconn()
        try:
            rows = await task
        except Exception:
            await pool.putconn(conn)
            raise
        await pool.putconn(conn)
        return rows
    except Exception:
        await courier.send()


def asserted_connection_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            assert conn is not None
            pool.putconn(conn)
    except Exception:
        courier.send()


def nothing_can_fail_clean(pool: ConnectionPool, rows):
    try:
        conn = pool.getconn()
        found = rows
        count = 0
        if found is None:
            pass
        pool.putconn(conn)
    except Exception:
        courier.send()


def undecided_property(pool: ConnectionPool, order):
    try:
        conn = pool.getconn()
        if order.ready:
            pass
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def undecided_setter(pool: ConnectionPool, order):
    try:
        conn = pool.getconn()
        order.state = "sent"
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def undecided_iteration(pool: ConnectionPool, rows):
    try:
        conn = pool.getconn()
        for row in rows:
            pass
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def undecided_property_in_loop_clean(pool: ConnectionPool, order, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            if order.ready:
                pass
            pool.putconn(conn)
    except Exception:
        courier.send()
