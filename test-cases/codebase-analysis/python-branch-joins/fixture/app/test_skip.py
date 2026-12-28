import pytest


def test_skip():
    try:
        import httpx
    except ImportError:
        pytest.skip()
    c = httpx.Client(base_url="http://localhost")
    c.get("/users/1/edit")


def test_control():
    import requests

    requests.get("/control")
