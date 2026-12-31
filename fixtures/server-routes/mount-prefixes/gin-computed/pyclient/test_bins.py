import httpx


def test_bins():
    httpx.get("http://localhost/v1/bins")
