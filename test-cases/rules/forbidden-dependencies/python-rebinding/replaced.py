import orders as provider

def activate():
    global provider
    import users as provider

def disable():
    global activate
    activate = lambda: None

disable()
activate()
current = provider.Status()
