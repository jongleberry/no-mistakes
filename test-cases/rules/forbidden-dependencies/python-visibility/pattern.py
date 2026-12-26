import harbor

def render(value):
    match value:
        case {"module": harbor}:
            return harbor.Status()
