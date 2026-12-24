"""Which outer handlers an error reaches after an inner handler, and what a handler leaves held."""

import courier
import psycopg
from psycopg_pool import ConnectionPool


def same_type_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except psycopg.Error:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def type_from_inner_tuple_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except (psycopg.Error, OSError):
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except OSError:
        courier.send()


def same_type_then_wider(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except psycopg.Error:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()
    except Exception:
        courier.send()  # reported: external-call


def same_type_without_release(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except psycopg.Error:
                raise
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


def related_type_in_loop_clean(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("select 1")
            except psycopg.Error:
                pool.putconn(conn)
                raise
            pool.putconn(conn)
    except psycopg.OperationalError:
        courier.send()


def other_type(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            conn.execute("select 1")
        except psycopg.Error:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except TimeoutError:
        courier.send()  # reported: external-call


def handler_uses_connection(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            conn.execute("insert")
        except Exception:
            conn.execute("update")
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def finally_uses_connection(pool: ConnectionPool):
    try:
        conn = pool.getconn()
        try:
            conn.execute("insert")
        except Exception:
            pass
        finally:
            conn.execute("update")
        pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


def handler_logs_in_loop_clean(pool: ConnectionPool, ids: list, log):
    try:
        for _ in ids:
            conn = pool.getconn()
            try:
                conn.execute("insert")
            except Exception:
                log.warning("skipped")
            pool.putconn(conn)
    except Exception:
        courier.send()


def guarded_rollback_that_logs_clean(pool: ConnectionPool, log):
    try:
        conn = pool.getconn()
        try:
            conn.execute("insert")
        except Exception:
            try:
                conn.rollback()
            except psycopg.Error:
                log.warning("rollback failed")
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except Exception:
        courier.send()


def cursor_before_try(pool: ConnectionPool, ids: list):
    try:
        for _ in ids:
            conn = pool.getconn()
            cur = conn.cursor()
            try:
                cur.execute("select 1")
            finally:
                cur.close()
                pool.putconn(conn)
    except Exception:
        courier.send()  # reported: external-call


# main: reported too, because reading a property might run code that throws.
def same_type_with_property(pool: ConnectionPool, order):
    try:
        conn = pool.getconn()
        try:
            conn.execute("select %s", [order.id])
        except psycopg.Error:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call
