from db import query


class Report(object):
    query = str
    for item in items:
        query(item)

    def read(self, items):
        for item in items:
            query(item)


async def fetch(item):
    query(item)


async def load(items):
    pending = []
    for item in items:
        pending.append(fetch(item))
        await fetch(item)
        await wrap(fetch(item))


def stream(item):
    yield query(item)


def iterate(item):
    yield from query(item)


def collect(items):
    out = []
    values = [2, 1]
    for item in items:
        out.append(stream(item))
        out.append(iterate(item))
        values.sort(key=query)
        values.sort(key=str)
        values.sort(key=lambda value: query(value))


def pending(items, source):
    out = []
    for item in items:
        out.append(map(query, [item]))
        out.append(filter(query, [item]))
        out.append(map(lambda value: query(value), [item]))
        exec(source)
        eval(source)


def deferred(items):
    stream_values = (query(item) for item in items)
    convert = lambda query: [query(item) for item in items]
    convert(str)
    for _ in items:
        next(stream_values)
    return [query(item) for item in items]


def sort_items(items, options):
    values = [2, 1]
    for item in items:
        values.sort(**options)


def other_exports(items):
    from db import lookup as fetch_name
    for item in items:
        fetch_name(item)


def eager(items):
    sum(query(item) for item in items)
    any(query(item) for item in items)
    ",".join(query(item) for item in items)
    gather(*(query(item) for item in items))


def deferred_consumer(items, sum):
    sum(query(item) for item in items)
    return (query(item) for item in items)
