import example.store

def fetch(item):
    return example.store.read_row(item)

def exception_binding(items):
    try:
        prepare()
    except LookupError as fetch:
        for item in items:
            fetch(item)

def star_binding(items, choice):
    match choice:
        case [*fetch]:
            for item in items:
                fetch(item)

def mapping_binding(items, choice):
    match choice:
        case {"id": key, **fetch}:
            for item in items:
                fetch(item)

def global_binding(items):
    global fetch
    for item in items:
        fetch(item)

def enclosing(items, callback):
    reload = callback

    def nested():
        nonlocal reload
        for item in items:
            reload(item)
    nested()
