import orders as provider

def advance():
    global provider
    import users as provider

results = [(advance(), provider.Status()) for _ in (0, 1)]
