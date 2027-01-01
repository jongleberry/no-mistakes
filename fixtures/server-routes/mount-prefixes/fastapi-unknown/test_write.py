import httpx


def test_write():
    httpx.post("/api/users")
