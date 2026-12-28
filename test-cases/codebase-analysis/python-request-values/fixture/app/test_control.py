import requests

def test_control(u):
    requests.get("/health")
