"""A handler that takes every error and releases leaves nothing held for an outer handler."""

import logging

import courier
from psycopg_pool import ConnectionPool


def except_exception_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except Exception:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def bare_except_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def except_base_exception_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except BaseException:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def except_tuple_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except (ValueError, Exception):
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def raise_reaches_the_handler_clean(pool: ConnectionPool, ids: list):
    try:
        for item in ids:
            conn = pool.getconn()
            try:
                if not item:
                    raise ValueError("empty")
                conn.execute("select 1")
            except Exception:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def rollback_before_release_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except Exception:
                logging.exception("query failed")
                conn.rollback()
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()


def rollback_in_finally_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            finally:
                conn.rollback()
                pool.putconn(conn)
    except Exception:
        courier.send()


def except_one_type(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except ValueError:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def except_tuple_of_types(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except (ValueError, KeyError):
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def one_handler_keeps_it(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except ValueError:
                raise
            except Exception:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def raised_again_without_release(pool: ConnectionPool, replica: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            conn.execute("select 1")
        except Exception:
            raise
        pool.putconn(conn)
        other = replica.getconn()
    except Exception:
        courier.send()  # reported: external-call
        raise
    replica.putconn(other)
