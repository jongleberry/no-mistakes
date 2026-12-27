import requests


def test_teams():
    assert requests.get("/v1/teams")
