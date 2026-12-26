import orders as provider

def advance():
    global provider
    import users as provider

results = [(provider.Status(), advance()) for _ in range(2)]
