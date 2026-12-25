"""A checkout before the outer `try`, with an inner handler that releases."""

import courier
import psycopg
from psycopg_pool import ConnectionPool


def same_type_clean(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
        except psycopg.Error:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def every_error_clean(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
        except Exception:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except Exception:
        courier.send()


def inner_finally_clean(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def try_inside_handler(pool: ConnectionPool, log):
    conn = pool.getconn()
    try:
        conn.execute("select 1")
    except Exception:
        try:
            log.warning("failed")
        except Exception:
            courier.send()  # reported: external-call
        pool.putconn(conn)
        raise
    pool.putconn(conn)


def other_type(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
        except psycopg.Error:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except TimeoutError:
        courier.send()  # reported: external-call


def other_type_released_in_inner_body(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        try:
            conn.execute("select 1")
            pool.putconn(conn)
        except psycopg.Error:
            pool.putconn(conn)
            raise
    except TimeoutError:
        courier.send()  # reported: external-call


def undecided_in_branch(pool: ConnectionPool, items, flag):
    conn = pool.getconn()
    try:
        if flag:
            for item in items:
                pass
            pool.putconn(conn)
        else:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


def undecided_in_loop(pool: ConnectionPool, batches, items, flag):
    conn = pool.getconn()
    try:
        while batches:
            if flag:
                for item in items:
                    pass
            break
        pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


def undecided_in_nested_try(pool: ConnectionPool, items):
    conn = pool.getconn()
    try:
        try:
            for item in items:
                pass
            pool.putconn(conn)
        finally:
            items.clear()
    except psycopg.Error:
        courier.send()  # reported: external-call


def statement_before_inner_try(pool: ConnectionPool):
    conn = pool.getconn()
    try:
        cur = conn.cursor()
        try:
            cur.execute("select 1")
        except psycopg.Error:
            pool.putconn(conn)
            raise
        pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call
