import psycopg
from pools import b, pool
import courier

a = b
b = a
pool = pool


def cyclic_pair():
    with a.connection() as conn:
        courier.send()
        b.getconn()


def self_cycle():
    with pool.connection() as conn:
        courier.send()
        pool.getconn()
