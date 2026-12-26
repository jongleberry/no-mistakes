import orders as api
FLAG = True

if FLAG:
    import orders as api

def init():
    global api
    if FLAG:
        import orders as api

init()
api.Status()
