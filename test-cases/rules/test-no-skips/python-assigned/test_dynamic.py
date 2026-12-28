import functools
import os
import pytest


def test_conditional():
    pass


if os.getenv("OFFLINE"):
    test_conditional = pytest.mark.skip(test_conditional)


def decorate(fn):
    return fn


def test_custom():
    pass


test_custom = decorate(test_custom)


def test_factory():
    pass


factory = lambda: decorate
test_factory = factory()(test_factory)


def test_metadata():
    pass


test_metadata = functools.wraps(test_custom)(test_metadata)


def test_source():
    pass


if os.getenv("OFFLINE"):
    test_alias = pytest.mark.skip(test_source)


def test_expression():
    pass


test_expression = pytest.mark.skip(test_expression) if os.getenv("OFFLINE") else test_expression


test_other = pytest.mark.skip(test_source) if os.getenv("OFFLINE") else test_source
