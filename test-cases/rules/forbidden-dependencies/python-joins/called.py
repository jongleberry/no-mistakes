import orders as api

def read():
    api.Status()

def run():
    global api
    for _ in (0, 1):
        read()
        import users as api

run()
import orders as api
