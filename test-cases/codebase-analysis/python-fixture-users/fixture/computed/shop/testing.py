"""Fixtures that other projects load as a pytest plugin."""

import pytest

PREFIX = "shop_"


@pytest.fixture(name=PREFIX + "till")
def make_till():
    return []


def empty(till):
    return till == []
