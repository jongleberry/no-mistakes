import requests
from unittest import TestCase

class TestHealth(TestCase):
    def setUp(self):
        self.url = "/health"

    def test_health(self):
        requests.get(self.url)
