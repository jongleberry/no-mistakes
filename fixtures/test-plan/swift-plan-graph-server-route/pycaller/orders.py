import requests


def fetch_order():
    return requests.get("/api/orders/1")
