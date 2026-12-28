import pytest


@pytest.fixture
def m(mocker):
    def nested():
        return mocker

    class Inner:
        def get(self):
            return mocker

    return object()


class TestPlain:
    @pytest.fixture(autouse=True)
    def prepare(self):
        self.tools = object()

    def test_other(self, m):
        self.tools.patch("shop.pricing.price")
        m.patch("shop.pricing.price")
