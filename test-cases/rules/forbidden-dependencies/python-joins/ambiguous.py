import orders as api
FLAG = True

def change():
    global api
    if FLAG:
        import users as api

change()
api.Status()
