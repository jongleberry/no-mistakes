import pytest

options = {"name": "local_pigment"}


@pytest.fixture(**options)
def pigment():
    return "blue"


def test_inherited_pigment(pigment):
    assert pigment == "amber"
