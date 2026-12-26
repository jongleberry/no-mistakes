import orders as provider

def activate():
    global provider
    import users as provider

def run():
    global activate
    activate = lambda: None
    activate()

run()
current = provider.Status()
