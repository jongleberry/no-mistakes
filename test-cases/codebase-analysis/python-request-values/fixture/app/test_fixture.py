import pytest
import requests

@pytest.fixture
def url():
    return "/health"

def test_fixture(url):
    requests.get(url)
