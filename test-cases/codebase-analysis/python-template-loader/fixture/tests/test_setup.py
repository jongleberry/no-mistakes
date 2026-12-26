from pathlib import Path
from jinja2 import Environment, FileSystemLoader


class TestSetup:
    def test_template(self):
        loader = FileSystemLoader(self.searchpath)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "setup"

    def setup_method(self):
        self.searchpath = Path(__file__).parent / "setup"


class TestSeparate:
    def setup_method(self):
        self.searchpath = Path(__file__).parent / "other"

    def test_directory(self):
        assert self.searchpath.is_dir()
