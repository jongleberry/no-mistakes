import courier
import psycopg
from psycopg_pool import ConnectionPool


# Code that nothing can judge, then a `finally` that releases: the outer handler holds nothing.


def handler_then_finally(pool: ConnectionPool, log):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
        except Exception:
            log.warning("failed")
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def loop_then_finally(pool: ConnectionPool, items):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def property_then_finally(pool: ConnectionPool, job):
    conn = pool.getconn()
    try:
        try:
            job.count += 1
            import os
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def finally_two_deep(pool: ConnectionPool, items):
    conn = pool.getconn()
    try:
        try:
            try:
                for item in items:
                    pass
            finally:
                pool.putconn(conn)
        finally:
            items.clear()
    except psycopg.Error:
        courier.send()


def scoped_checkout_in_try(pool: ConnectionPool, items, log):
    try:
        with pool.connection() as conn:
            try:
                for item in items:
                    pass
            except Exception:
                log.warning("failed")
    except psycopg.Error:
        courier.send()


# A statement before the inner `try` can still fail while the connection is held.


def statement_before_finally(pool: ConnectionPool, log):
    conn = pool.getconn()
    try:
        conn.execute("select 1")
        try:
            log.warning("start")
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


def finally_on_one_path(pool: ConnectionPool, items, flag):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
        finally:
            if flag:
                pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


# The body releases and the `finally` releases once more. An error from the loop passes through it.


def released_in_body_and_finally(pool: ConnectionPool, items):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
            pool.putconn(conn)
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def released_in_body_then_guarded(pool: ConnectionPool, items):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
            pool.putconn(conn)
            conn = None
        finally:
            if conn is not None:
                pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def released_in_body_and_on_one_path(pool: ConnectionPool, items, flag):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
            pool.putconn(conn)
        finally:
            if flag:
                pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call
