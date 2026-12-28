from django.test import Client
import httpx

def test_profiles(uid):
    Client().get("/profiles/" f"{uid}")
    httpx.get(f"/users/{uid}/edit")
