def fetch(item):
    return example.store.read_row(item)

def load(items):
    fetch = len
    for item in items:
        fetch(item)
