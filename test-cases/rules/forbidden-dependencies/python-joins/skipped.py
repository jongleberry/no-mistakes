import orders as api

def reload():
    global api
    import orders as api

results = [reload() for _ in range(2)]
api.Status()
