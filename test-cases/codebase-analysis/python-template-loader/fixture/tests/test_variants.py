import os
from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


if os.getenv("EARLY"):
    class Parent:
        def loader(self, directory):
            return FileSystemLoader(directory)
else:
    class Parent:
        def loader(self, directory):
            return None


class TestVariants(Parent):
    def test_variant(self):
        loader = self.loader(ROOT / "variants")
        if loader:
            assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


@pytest.fixture(params=[ROOT / "fixture_params", pytest.param(ROOT / "wrapped", id="wrapped")])
def directory(request):
    return request.param


def test_fixture(directory):
    loader = FileSystemLoader(directory)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


class First:
    directory = ROOT / "ancestor_a"


class Second:
    directory = ROOT / "ancestor_b"


if os.getenv("EARLY"):
    class Choice(First):
        pass
else:
    class Choice(Second):
        pass


class TestChoice(Choice):
    def test_choice(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


def test_named():
    if (directory := ROOT / "named"):
        loader = FileSystemLoader(directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


class TestProviders:
    if os.getenv("EARLY"):
        @pytest.fixture
        def folder(self):
            return ROOT / "provider_a"
    else:
        @pytest.fixture
        def folder(self):
            return ROOT / "provider_b"

    def test_provider(self, folder):
        loader = FileSystemLoader(folder)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
