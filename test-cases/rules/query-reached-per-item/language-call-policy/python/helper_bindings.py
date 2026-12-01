def fetch(item):
    return item

def load(items, callback):
    fetch = callback
    for item in items:
        fetch(item)

def outer():
    def hidden(item):
        example.store.read_row(item)

class Store:
    def method(self, item):
        example.store.read_row(item)

def unproven(items):
    for item in items:
        hidden(item)
        method(item)

def proven(item):
    example.store.read_row(item)

def visible(items):
    for item in items:
        proven(item)


def comprehension(items, callbacks):
    [proven(item) for proven in callbacks]
    for item in items:
        proven(item)
