from pathlib import Path
import pytest
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


class TestConfigured:
    def setup_method(self):
        self.configure(ROOT / "configured")

    def configure(self, directory):
        self.searchpath = directory

    def test_directory(self):
        loader = FileSystemLoader(self.searchpath)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


def test_extend():
    directories = [ROOT / "empty"]
    directories += [ROOT / "extra"]
    loader = FileSystemLoader(directories)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


@pytest.mark.parametrize("directory", [ROOT / "parameters", ROOT / "more_params"])
def test_parameter(directory):
    loader = FileSystemLoader(directory)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
