import db
from db import query
from db import query as reduce


def reset():
    global reduce
    from functools import reduce


def process(groups):
    reset()
    for ids in groups:
        list(iter(query, None))
        iter(ids)
        reduce(max, ids)
        bytes(source=(db.query(i) for i in ids))
        bytearray(source=(db.query(i) for i in ids))


def deferred(ids, bytes):
    bytes(source=(db.query(i) for i in ids))
    return iter(query, None)
