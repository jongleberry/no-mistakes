import orders as provider

def helper(provider):
    return provider

def advance():
    global provider
    import users as provider

results = [(helper(0), provider.Status(), advance()) for _ in (0, 1)]
