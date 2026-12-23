"""A handler starts without a connection when the checkout is what failed."""

import courier
from psycopg_pool import ConnectionPool


def checkout_timeout_clean(pool: ConnectionPool):
    try:
        conn = pool.getconn()
    except TimeoutError:
        courier.send()
        raise
    conn.execute("select 1")
    pool.putconn(conn)


async def awaited_checkout_timeout_clean(pool: ConnectionPool):
    try:
        conn = await pool.acquire()
    except TimeoutError:
        await courier.send()
        raise
    await pool.release(conn)


def checkout_then_return_clean(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        return conn
    except TimeoutError:
        courier.send()
        raise


def returned_checkout_clean(pool: ConnectionPool):
    try:
        return pool.getconn()
    except TimeoutError:
        courier.send()
        raise


def query_after_checkout(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        conn.execute("select 1")
    except TimeoutError:
        courier.send()  # reported: external-call


def second_checkout_fails(pool: ConnectionPool, replica: ConnectionPool):
    try:
        conn = pool.getconn()
        other = replica.getconn()
    except TimeoutError:
        courier.send()  # reported: external-call
        raise
    pool.putconn(conn)
    replica.putconn(other)


def assert_after_checkout(pool: ConnectionPool, ready: bool):
    try:
        conn = pool.getconn()
        assert ready
    except AssertionError:
        courier.send()  # reported: external-call
    pool.putconn(conn)


def raise_after_checkout(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        raise ValueError(conn)
    except ValueError:
        courier.send()  # reported: external-call


def yield_after_checkout(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        yield conn
    except ValueError:
        courier.send()  # reported: external-call


def finally_after_checkout(pool: ConnectionPool):
    try:
        conn = pool.getconn()
    finally:
        courier.send()  # reported: external-call
    pool.putconn(conn)


def query_on_checkout(pool: ConnectionPool):
    try:
        pool.getconn().execute("select 1")
    except Exception:
        courier.send()  # reported: external-call


def returned_query_on_checkout(pool: ConnectionPool):
    try:
        return pool.getconn().execute("select 1")
    except Exception:
        courier.send()  # reported: external-call


async def awaited_query_on_checkout(pool: ConnectionPool):
    try:
        await (await pool.acquire()).execute("select 1")
    except Exception:
        await courier.send()  # reported: external-call
