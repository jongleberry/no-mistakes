import pytest


@pytest.fixture
def pigment():
    return "amber"


@pytest.fixture
def tint(pigment):
    return pigment


@pytest.fixture
def database():
    return "shared"
