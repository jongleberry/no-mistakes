import orders as provider

def advance():
    global provider
    import users as provider
    return 1

results = [y for x in [0, 1] for y in [provider.Status(), advance()]]
