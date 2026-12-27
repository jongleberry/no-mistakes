import db


def consume(ids):
    for row in (db.query(i) for i in ids):
        pass
    rows = [row for row in (db.query(i) for i in ids)]
    min(db.query(i) for i in ids)
    max(db.query(i) for i in ids)
    rows.extend(db.query(i) for i in ids)
    keys = set()
    keys.update(db.query(i) for i in ids)
    pairs = {}
    pairs.update((i, db.query(i)) for i in ids)
    merged = [*(db.query(i) for i in ids)]
    return merged


def delegate(ids):
    yield from (db.query(i) for i in ids)


def deferred(ids, max):
    pending = (db.query(i) for i in ids)
    max(db.query(i) for i in ids)
    return (db.query(i) for i in ids)


def nested(ids):
    return (row for row in (db.query(i) for i in ids))


def unpack(ids):
    first, *rest = (db.query(i) for i in ids)
    return first in (db.query(i) for i in ids)


def stored_argument(ids):
    values = []
    values.append(db.query(i) for i in ids)
    return values
