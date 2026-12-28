import requests

def test_external(uid):
    requests.get("https://external.example/users/{}/edit".format(uid))
    requests.get("https://external.example/users/%s/edit" % uid)
    requests.get("https://external.example/users/" + uid + "/edit")
    requests.get(f"http://localhost?key={uid}")
