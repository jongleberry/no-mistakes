from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent / "lexical"


def make_loader():
    return FileSystemLoader(ROOT)


def initialize():
    ROOT = Path(__file__).parent / "other"
    assert ROOT.is_dir()
    return make_loader()


LOADER = initialize()
ROOT = Path(__file__).parent / "late_global"


def test_early():
    assert Environment(loader=LOADER).get_template("card.html").render().strip() == "lexical"


class TestAutouse:
    @pytest.fixture(autouse=True)
    def prepare(self):
        self.directory = Path(__file__).parent / "autouse"
        yield
        self.directory = None

    def test_ready(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "autouse"


def test_source():
    loader = FileSystemLoader(Path(__file__).parent.parent / "src" / "app" / "templates")
    assert Environment(loader=loader).get_template("card.html").render().strip() == "source"
