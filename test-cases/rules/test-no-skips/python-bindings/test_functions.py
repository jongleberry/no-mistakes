import pytest

def test_control(): pytest.skip("control")

def test_a(): pytest.skip("wrapped")
test_a = wrap(test_a)
def test_copy(): pytest.skip("wrapped")

def test_removed(): pytest.skip("removed")
test_removed = None

def test_one(): pytest.skip("one")
if CI:
    test_one = None

if CI:
    def test_both(): pytest.skip("both")
else:
    def test_both(): pass

try:
    def test_try(): pytest.skip("try")
except ImportError:
    def test_try(): pass

test_url = "local"
if CI:
    test_url = "ci"

def setup_module(): pytest.skip("module hook")
if CI:
    setup_module = other

def test_alias(): pytest.skip("identity")
test_alias = test_alias

def test_dynamic(): pytest.skip("dynamic")
test_dynamic = choose()

if CI:
    TestData = 1
else:
    TestData = 2
