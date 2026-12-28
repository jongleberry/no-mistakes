import pytest


def helper():
    pass


class Suite:
    def test_method(self):
        pass


test_case = pytest.mark.skip(helper)
TestAlias = pytest.mark.skip(Suite)


@pytest.mark.skip
def test_control():
    pass


class Hidden:
    __test__ = False

    def test_hidden(self):
        pass


TestHidden = pytest.mark.skip(Hidden)
