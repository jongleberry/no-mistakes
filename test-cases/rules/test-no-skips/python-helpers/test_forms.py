import pytest

offline = pytest.mark.skip(reason="offline")


async def fetch():
    assert 4


marked = offline(fetch)
test_async = pytest.mark.slow(marked)


class TestMethods:
    def helper(self):
        assert 5

    helper = pytest.mark.skipif(True, reason="off")(helper)
    test_method = pytest.mark.slow(helper)


def stacked():
    assert 6


stacked = pytest.mark.slow(pytest.mark.skip(stacked))
test_stack = stacked
