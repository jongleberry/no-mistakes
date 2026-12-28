import requests

def test_control(uid):
    requests.get(f"/other/{uid}/edit")
    requests.get(f"https://other.example/users/{uid}/edit")
    requests.get(f"//other.example/users/{uid}/edit")
    cache.get(f"/users/{uid}/edit")
    requests.get(f"https://external.example/search?q={uid}")
    requests.get("/users/{}/edit".format(uid))
    requests.get("/users/%s/edit" % uid)
    requests.get("/users/" + uid + "/edit")
