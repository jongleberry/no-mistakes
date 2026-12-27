@cache.get(key)
def cached():
    return []

private = []
result = {"added": add_routes(private)}

KEY = "/not-a-route"


@cache.get(KEY)
def cached_named():
    return []

import requests

requests.get("/files")
requests.get("/item/42.xml")
requests.get("/item/abc.json")
requests.get("/archive/a/b")
requests.get("/article/w-hello.html")
requests.get("/article/v-hello!.html")
requests.get("/raw/.txt")
