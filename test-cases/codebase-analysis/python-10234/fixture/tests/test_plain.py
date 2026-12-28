import pytest


def make_base():
    class Plain:
        @pytest.fixture
        def widget(self):
            return object()

    return Plain


Base = make_base()


class TestPlain(Base):
    def test_price(self, widget):
        widget.patch("shop.pricing.price")


def helper(mocker):
    mocker.patch("shop.pricing.price")


@pytest.fixture
def a(b):
    return b


@pytest.fixture
def b(a):
    return a


def test_cycle(a):
    a.patch("shop.pricing.price")


class TestOther:
    @pytest.fixture
    def local(self):
        return object()

    def test_price(self, forwarded):
        forwarded.patch("shop.pricing.price")
