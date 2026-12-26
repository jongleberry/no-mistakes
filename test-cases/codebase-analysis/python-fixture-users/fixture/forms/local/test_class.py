from unittest import TestCase

import pytest


class CacheCase(TestCase):
    @pytest.fixture(autouse=True)
    def _warm(self, cache):
        self.cache = cache

    def test_cache(self):
        self.assertEqual(self.cache, {})
