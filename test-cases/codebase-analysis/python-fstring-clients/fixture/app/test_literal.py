import requests
import routes

def test_literal():
    assert requests.get("/users/abc/edit")
