import pytest
import unittest

@pytest.fixture
def dependency():
    pytest.skip("fixture selection")

@pytest.mark.parametrize("value", [pytest.param(1, marks=pytest.mark.skip)])
def test_parameter(value):
    assert value

class Custom(unittest.TestCase):
    def runTest(self):
        self.skipTest("custom suite")

def load_tests(loader, tests, pattern):
    return unittest.TestSuite([Custom()])
