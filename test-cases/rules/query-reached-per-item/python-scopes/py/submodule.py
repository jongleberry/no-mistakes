from db import lookup
from db.helpers import fetch
from db.helpers import fetch as load


def helper(item):
    return load(item)


def read(items):
    rows = [2, 1]
    for item in items:
        fetch(item)
        load(item)
        helper(item)
        lookup(item)
    rows.sort(key=fetch)
