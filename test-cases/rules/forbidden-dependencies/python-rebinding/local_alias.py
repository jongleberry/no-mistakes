import orders as api

def swap():
    global api
    import users as api

def run():
    import orders as api
    return [(api.Status, swap()) for _ in (0, 1)]

results = run()
