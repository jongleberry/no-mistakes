"""A checkout in the body of the outer `try`, released after code that nothing can judge."""

import courier
import psycopg
from psycopg_pool import ConnectionPool


def undecided_in_branch(pool: ConnectionPool, items, flag):
    try:
        conn = pool.getconn()
        if flag:
            for item in items:
                pass
            pool.putconn(conn)
        else:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()  # reported: external-call


def undecided_in_nested_try(pool: ConnectionPool, items):
    try:
        conn = pool.getconn()
        try:
            for item in items:
                pass
            pool.putconn(conn)
        finally:
            items.clear()
    except psycopg.Error:
        courier.send()  # reported: external-call


def finally_releases(pool: ConnectionPool, items):
    try:
        conn = pool.getconn()
        try:
            for item in items:
                pass
            pool.putconn(conn)
        finally:
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()


def undecided_before_checkout(pool: ConnectionPool, items, flag):
    try:
        if flag:
            for item in items:
                pass
        conn = pool.getconn()
        pool.putconn(conn)
    except psycopg.Error:
        courier.send()


# Quiet: the checkout itself is in the branch.
def checkout_in_branch(pool: ConnectionPool, items, flag):
    try:
        if flag:
            conn = pool.getconn()
            for item in items:
                pass
            pool.putconn(conn)
    except psycopg.Error:
        courier.send()
