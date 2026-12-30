import httpx


def test_users():
    httpx.get("/api/users")
