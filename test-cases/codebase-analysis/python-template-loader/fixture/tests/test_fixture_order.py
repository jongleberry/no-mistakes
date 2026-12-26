import os
from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


class TestRequested:
    @pytest.fixture
    def prepared(self):
        self.directory = ROOT / "requested"

    @pytest.fixture
    def selected(self):
        self.marked = ROOT / "marked"

    def test_explicit(self, prepared):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "requested"

    @pytest.mark.usefixtures("selected")
    def test_marked(self):
        loader = FileSystemLoader(self.marked)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "marked"


class TestOrdering:
    @pytest.fixture(autouse=True)
    def directory(self, root):
        self.searchpath = self.base / "ordered"

    @pytest.fixture(autouse=True)
    def root(self):
        self.base = ROOT

    def test_order(self):
        loader = FileSystemLoader(self.searchpath)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "ordered"


if os.getenv("EARLY"):
    def alternate(directory):
        return FileSystemLoader(directory)
else:
    def alternate(directory):
        return None


def test_alternate():
    loader = alternate(ROOT / "alternate")
    if loader:
        assert Environment(loader=loader).get_template("card.html").render().strip() == "alternate"


def test_comprehension():
    loaders = [FileSystemLoader(directory) for directory in (ROOT / "comprehension",)]
    assert Environment(loader=loaders[0]).get_template("card.html").render().strip() == "comprehension"


@pytest.mark.usefixtures("setup_directory")
class TestClassMark:
    @pytest.fixture
    def setup_directory(self):
        self.directory = ROOT / "classmark"

    def test_mark(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "classmark"
