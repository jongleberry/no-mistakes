def fetch(item):
    return example.store.read_row(item)

def load(items, apply):
    for item in items:
        apply(lambda fetch: fetch(item))
