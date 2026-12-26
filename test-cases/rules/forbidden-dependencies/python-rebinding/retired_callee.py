import orders as api

def read():
    return api.Status()

def swap():
    global api, read
    import users as api
    read = lambda: None
    return 1

results = [(read(), swap()) for _ in (0, 1)]
