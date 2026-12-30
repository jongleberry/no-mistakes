import httpx


def test_users():
    httpx.get("/root/api/inner/users")
