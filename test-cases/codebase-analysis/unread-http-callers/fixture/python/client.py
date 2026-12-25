import requests


def pay():
    return requests.get("/api/pay")
