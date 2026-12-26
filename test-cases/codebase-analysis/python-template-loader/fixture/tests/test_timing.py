from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent / "early"


class TestTiming:
    loader = FileSystemLoader(ROOT)
    parent = Path(__file__).parent

    def test_early(self):
        assert Environment(loader=self.loader).get_template("card.html").render().strip() == "early"

    def test_later(self):
        loader = FileSystemLoader(ROOT)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "later"

    def test_parent(self):
        loader = FileSystemLoader(self.parent / "attribute")
        assert Environment(loader=loader).get_template("card.html").render().strip() == "attribute"


ROOT = Path(__file__).parent / "later"
