import requests


def test_api():
    assert requests.patch("/items/1")


def test_products():
    assert requests.get("/products")


def test_catalog():
    assert requests.patch("/catalog")
