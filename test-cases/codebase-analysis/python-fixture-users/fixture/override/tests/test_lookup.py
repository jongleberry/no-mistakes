import pytest


@pytest.mark.parametrize("item", ["tmp_path", "warehouse"])
def test_lookup(request, item):
    value = request.getfixturevalue(item)
    assert value is not None
