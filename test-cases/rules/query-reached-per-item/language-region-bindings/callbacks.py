from example import store

def load(rows, dispatch):
    filter(None, rows)
    dispatch(selector=lambda: store.read_row("deferred"))
    sorted(rows, key=lambda: store.read_row("sort"))
    sorted(rows, key=None)
