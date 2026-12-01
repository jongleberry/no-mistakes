import functools

def load(items, callback):
    map(lambda item: example.store.read_row(item), items)
    filter(callback, items)
    functools.reduce(lambda acc, item: example.store.read_row(item), items)
    unknown(lambda item: example.store.read_row(item))
    sorted(items, key=callback)
