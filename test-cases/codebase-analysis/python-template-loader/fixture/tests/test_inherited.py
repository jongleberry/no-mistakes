from pathlib import Path
from jinja2 import Environment, FileSystemLoader


class Base:
    searchpath = Path(__file__).parent / "inherited"
    alternative = Path(__file__).parent / "other"


class TestDerived(Base):
    alternative = Path(__file__).parent / "overridden"

    def test_paths(self):
        loader = FileSystemLoader([self.searchpath])
        assert Environment(loader=loader).get_template("card.html").render().strip() == "inherited"

    def test_override(self):
        loader = FileSystemLoader(self.alternative)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "overridden"
