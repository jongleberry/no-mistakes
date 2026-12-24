"""Which errors leave a handler that is still cleaning up, and which ones skip it."""

import asyncio

import courier
import psycopg
from psycopg_pool import AsyncConnectionPool, ConnectionPool


def guarded_rollback_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except Exception:
                try:
                    conn.rollback()
                except psycopg.Error:
                    pass
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def guarded_rollback_in_finally_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            finally:
                try:
                    conn.rollback()
                except psycopg.Error:
                    pass
                pool.putconn(conn)
    except Exception:
        courier.send()


def raises_from_guarded_rollback(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except Exception:
                try:
                    conn.rollback()
                except psycopg.Error as error:
                    raise RuntimeError("rollback failed") from error
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def checkout_in_handler(pool: ConnectionPool, cache: dict, key: str):
    try:
        try:
            return cache[key]
        except KeyError:
            conn = pool.getconn()
            conn.execute("select 1")
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call
        raise


def checkout_in_handler_clean(pool: ConnectionPool, cache: dict, key: str):
    try:
        try:
            return cache[key]
        except KeyError:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            finally:
                pool.putconn(conn)
    except Exception:
        courier.send()
        raise


async def cancellation_skips_exception(pool: AsyncConnectionPool):
    try:
        conn = await pool.getconn()
        try:
            await conn.execute("select 1")
        except Exception:
            await pool.putconn(conn)
            raise
        await pool.putconn(conn)
    except asyncio.CancelledError:
        await courier.send()  # reported: external-call
        raise


def interrupt_skips_exception(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except Exception:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except (KeyboardInterrupt, SystemExit):
        courier.send()  # reported: external-call
        raise


async def cancellation_beside_exception_clean(pool: AsyncConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = await pool.getconn()
            try:
                await conn.execute("select 1")
            except Exception:
                await pool.putconn(conn)
                raise
            await pool.putconn(conn)
    except asyncio.CancelledError:
        raise
    except Exception:
        await courier.send()


async def cancellation_released_clean(pool: AsyncConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = await pool.getconn()
            try:
                await conn.execute("select 1")
            except asyncio.CancelledError:
                await pool.putconn(conn)
                raise
            except Exception:
                await pool.putconn(conn)
                raise
            await pool.putconn(conn)
    except BaseException:
        await courier.send()


async def cancellation_released_in_finally_clean(pool: AsyncConnectionPool):
    try:
        conn = await pool.getconn()
        try:
            await conn.execute("select 1")
        except Exception:
            raise
        finally:
            await pool.putconn(conn)
    except asyncio.CancelledError:
        await courier.send()
        raise


async def cancellation_handler_releases_clean(pool: AsyncConnectionPool):
    conn = await pool.getconn()
    try:
        try:
            await conn.execute("select 1")
        except ValueError:
            raise
    except asyncio.CancelledError:
        await pool.putconn(conn)
        await courier.send()
        raise
    await pool.putconn(conn)
    await courier.send()


async def cancellation_raised_again(pool: AsyncConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = await pool.getconn()
            try:
                await conn.execute("select 1")
            except asyncio.CancelledError:
                raise
            except Exception:
                await pool.putconn(conn)
                raise
            await pool.putconn(conn)
    except asyncio.CancelledError:
        await courier.send()  # reported: external-call
        raise


async def ordinary_raise_is_no_cancellation_clean(pool: AsyncConnectionPool, failure: ValueError):
    try:
        conn = await pool.getconn()
        try:
            raise failure
        except Exception:
            await pool.putconn(conn)
            raise
    except asyncio.CancelledError:
        await courier.send()
        raise
