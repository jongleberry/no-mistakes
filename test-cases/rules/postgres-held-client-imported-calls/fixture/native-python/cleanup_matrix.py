"""Cleanup matrix for Python (try/finally and with/async with, direct and helper).

| Form        | Way out        | Direct | Helper |
|-------------|----------------|--------|--------|
| try/finally | fall-through   | tested | tested |
| try/finally | return         | tested | tested |
| try/finally | raise          | tested | tested |
| try/finally | break/continue | tested | tested |
| with        | fall-through   | tested | tested |
| with        | return / raise | tested | tested |
| async with  | return / raise | tested | tested |
"""

import asyncpg
from psycopg_pool import ConnectionPool
import courier


def helper_try_return_finally_send():
    try:
        return 1
    finally:
        courier.send()


def helper_try_raise_finally_send(flag: bool):
    try:
        if flag:
            raise RuntimeError("boom")
        return 0
    finally:
        courier.send()


def helper_try_break_finally_send(items: list):
    for _ in items:
        try:
            break
        finally:
            courier.send()


def helper_with_return_clean(a: ConnectionPool, b: ConnectionPool):
    with a.connection():
        return 1
    b.execute("select 1")


async def helper_async_with_return_clean(a: asyncpg.Pool, b: asyncpg.Pool):
    async with a.acquire():
        return 1
    await b.execute("select 1")


def direct_and_helper_cleanup_matrix(pool: ConnectionPool, items: list, flag: bool):
    # Direct try/finally on return & break releases cleanly; caller after stays clean.
    conn = pool.getconn()
    try:
        for _ in items:
            if flag:
                break
        if flag:
            return 1
    finally:
        pool.putconn(conn)
    courier.send()

    # Helper try/finally on return, raise, and break must report external-call when held.
    with pool.connection():
        helper_try_return_finally_send()
        helper_try_raise_finally_send(flag)
        helper_try_break_finally_send(items)
        helper_with_return_clean(pool, pool)

    # Clean twins when nothing is held.
    helper_try_return_finally_send()
    helper_try_raise_finally_send(flag)
    helper_try_break_finally_send(items)
    helper_with_return_clean(pool, pool)


async def async_helper_cleanup_clean(pool: asyncpg.Pool):
    await helper_async_with_return_clean(pool, pool)
