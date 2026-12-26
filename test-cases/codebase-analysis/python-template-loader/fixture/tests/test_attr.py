from pathlib import Path
from jinja2 import Environment, FileSystemLoader


class TestCard:
    searchpath = Path(__file__).parent / "attr"

    def test_attr(self):
        searchpath = Path(__file__).parent / "other"
        assert searchpath != self.searchpath
        loader = FileSystemLoader(self.searchpath)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
