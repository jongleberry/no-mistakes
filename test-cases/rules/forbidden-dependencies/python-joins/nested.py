import users as api
FLAG = True

def inner():
    global api
    if FLAG:
        import orders as api

def outer():
    global api
    import orders as api
    inner()
    api.Status()

outer()
