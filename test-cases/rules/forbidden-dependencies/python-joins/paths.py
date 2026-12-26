import orders as api
FLAG = True

def change():
    global api
    try:
        if FLAG:
            import orders as api
    except ImportError:
        pass
    match FLAG:
        case True:
            import orders as api
    for _ in range(2):
        import orders as api

change()
api.Status()
