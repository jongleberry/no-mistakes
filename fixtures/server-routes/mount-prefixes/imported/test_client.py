import httpx


def test_items():
    httpx.get("/api/items")
