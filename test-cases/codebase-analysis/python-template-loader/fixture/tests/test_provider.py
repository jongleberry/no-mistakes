from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

if __name__:
    from jinja2 import FileSystemLoader as Loader
else:
    from jinja2 import PackageLoader as Loader


def test_alias():
    loader = Loader(Path(__file__).parent / "imports")
    assert Environment(loader=loader).get_template("card.html").render().strip() == "imports"


def test_provider(returned):
    loader = FileSystemLoader(returned)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "returned"


@pytest.fixture
def returned(base):
    return base / "returned"


@pytest.fixture
def base():
    return Path(__file__).parent


class TestYield:
    @pytest.fixture(name="search")
    def pages(self, base):
        yield base / "yielded"

    def test_yielded(self, search):
        loader = FileSystemLoader(search)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "yielded"
