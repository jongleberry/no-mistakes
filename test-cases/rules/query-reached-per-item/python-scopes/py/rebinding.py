from db import query
from db import query as kept
from functools import reduce


def reset():
    global query
    query = str


def inspect_import():
    global kept
    return kept


def load(items):
    reset()
    for item in items:
        query(item)
        kept(item)


def enclosed(items):
    from db import query as lookup

    def replace():
        nonlocal lookup
        lookup = str

    replace()
    for item in items:
        lookup(item)


def expressions(items):
    reduce(lambda acc, value: (yield kept(value)), items, None)
    reduce(lambda acc, value: kept(value), items, None)


def assignments(items):
    run = lambda: ((kept := str), [kept(item) for item in items])
    run()
    return [kept(item) for item in items]


def defaults(items):
    run = lambda fn=(kept := str): fn
    run()
    return [kept(item) for item in items]


def named_defaults(items):
    def run(fn=(kept := str)):
        return fn
    run()
    return [kept(item) for item in items]


for value in [-1]:
    abs(value)
sorted([1, 2], key=abs)
from db import query as abs
for value in [-1]:
    abs(value)
sorted([1, 2], key=abs)
