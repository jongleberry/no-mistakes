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
