import pytest


@pytest.fixture
def source(request):
    return "warehouse"


@pytest.mark.parametrize("source", ["capsys"], indirect=True)
def test_indirect(request, source):
    value = request.getfixturevalue(source)
    assert value == 7
