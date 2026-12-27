import pytest

@pytest.mark.skip(reason="pending")
def test_first():
    value = compute()
    assert value == 42

def test_second():
    value = compute()
    assert value == 42
