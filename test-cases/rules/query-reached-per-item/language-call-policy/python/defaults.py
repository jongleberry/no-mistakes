def fetch(item, row=example.store.read_row(0)):
    return row

def load(items):
    for item in items:
        fetch(item)

def define_inside_loop(items):
    for item in items:
        def nested(row=example.store.read_row(item)):
            return row
