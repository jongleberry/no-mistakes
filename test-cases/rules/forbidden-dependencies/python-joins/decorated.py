def identity(fn):
    return fn

def current():
    pass

@identity
def replace():
    global current
    current = None

replace()
