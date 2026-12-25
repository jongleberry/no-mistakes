import requests


# The café till.
def pay():
    return requests.get("/api/pay")
