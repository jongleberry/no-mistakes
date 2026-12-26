import orders as api

def swap():
    global api
    import users as api

results = [(api.Status, swap()) for _ in {**{0: 1, 1: 2}}]
import orders as api
