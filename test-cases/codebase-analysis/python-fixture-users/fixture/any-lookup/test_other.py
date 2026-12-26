import pytest


@pytest.mark.parametrize("name", ["db"])
def test_other(request, name):
    assert request.getfixturevalue(name)
