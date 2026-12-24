"""Every target of a chained assignment gets the assigned value."""

import courier
from psycopg_pool import ConnectionPool

primary = replica = ConnectionPool("postgres://example.invalid/chained")


def second_target_is_the_pool(pool: ConnectionPool):
    a = b = pool
    with a.connection():
        b.execute("select 1")  # reported: held-pool-query


def later_target_loses_old_pool_clean(pool: ConnectionPool, other: ConnectionPool):
    first = second = pool
    first = second = other
    with pool.connection():
        first.execute("select 1")
        second.execute("select 2")


def second_target_releases_clean(pool: ConnectionPool):
    conn = held = pool.getconn()
    conn.execute("select 1")
    pool.putconn(held)
    courier.send()


def unnamed_first_target(pool: ConnectionPool, cache: dict):
    cache["pool"] = shared = pool
    with pool.connection():
        shared.execute("select 1")  # reported: held-pool-query


def module_targets():
    with primary.connection():
        replica.execute("select 1")  # reported: held-pool-query


class ChainedAttributes:
    def __init__(self, pool: ConnectionPool):
        self.reader = self.writer = pool

    def writer_is_a_pool(self):
        conn = self.writer.getconn()
        courier.send()  # reported: external-call
        self.writer.putconn(conn)
        courier.send()
