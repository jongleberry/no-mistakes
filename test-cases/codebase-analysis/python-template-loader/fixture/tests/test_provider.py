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


@pytest.fixture
def environment(request):
    return Environment(loader=FileSystemLoader(request.param))


@pytest.mark.parametrize("environment", [Path(__file__).parent / "indirect"], indirect=True)
def test_indirect(environment):
    assert environment.get_template("card.html").render().strip() == "card"


@pytest.mark.parametrize("environment,name", [(Path(__file__).parent / "subset", "card.html")], indirect=["environment"])
def test_subset(environment, name):
    assert environment.get_template(name).render().strip() == "card"


@pytest.fixture
def delegated():
    yield from [Path(__file__).parent / "delegated"]


def test_delegated(delegated):
    loader = FileSystemLoader(delegated)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
