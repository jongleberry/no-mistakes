"""An error partway through a nested block skips the release that follows it."""

import courier
from psycopg_pool import ConnectionPool


def release_skipped_inside_branch(pool: ConnectionPool, flag: bool):
    try:
        if flag:
            conn = pool.getconn()
            conn.execute("select 1")
            pool.putconn(conn)
    except ValueError:
        courier.send()  # reported: external-call


def finally_inside_branch_clean(pool: ConnectionPool, flag: bool):
    try:
        if flag:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            finally:
                pool.putconn(conn)
    except ValueError:
        courier.send()


def release_skipped_inside_loop(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            conn.execute("select 1")
            pool.putconn(conn)
    except ValueError:
        pool.execute("select 2")  # reported: held-pool-query


def scoped_connection_inside_loop_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            with pool.connection() as conn:
                conn.execute("select 1")
    except ValueError:
        pool.execute("select 2")


def finally_at_top_of_try_clean(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            conn.execute("select 1")
        finally:
            pool.putconn(conn)
    except ValueError:
        courier.send()


def error_reaches_finally(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        conn.execute("select 1")
        pool.putconn(conn)
    finally:
        courier.send()  # reported: external-call


def handler_releases_then_raises_clean(pool: ConnectionPool, lock):
    try:
        with lock:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except ValueError:
                raise
            finally:
                pool.putconn(conn)
    except ValueError:
        courier.send()


def guarded_finally_clean(pool: ConnectionPool, lock):
    try:
        with lock:
            conn = None
            try:
                conn = pool.getconn()
                conn.execute("select 1")
            finally:
                if conn is not None:
                    pool.putconn(conn)
    except ValueError:
        courier.send()


def handler_checks_connection_clean(pool: ConnectionPool):
    conn = None
    try:
        conn = pool.getconn()
        conn.execute("select 1")
        pool.putconn(conn)
    except ValueError:
        if not conn:
            courier.send()
            return
        pool.putconn(conn)
        courier.send()


def release_only_when_flagged(pool: ConnectionPool, flag: bool):
    try:
        conn = pool.getconn()
        conn.execute("select 1")
    finally:
        if flag:
            pool.putconn(conn)
    courier.send()  # reported: external-call


def returns_with_finally_clean(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            return conn.execute("select 1")
        finally:
            pool.putconn(conn)
    except ValueError:
        courier.send()


def returns_without_release(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        return conn.execute("select 1")
    except ValueError:
        courier.send()  # reported: external-call
