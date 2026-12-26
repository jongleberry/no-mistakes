from pathlib import Path
from jinja2 import Environment, FileSystemLoader


class Base:
    directory = Path(__file__).parent / "unused"

    def setup_method(self):
        self.templates = Path(__file__).parent / "base_setup"


class Left(Base):
    pass


class Right(Base):
    directory = Path(__file__).parent / "diamond"


class TestDiamond(Left, Right):
    def test_paths(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "diamond"

    def test_setup(self):
        loader = FileSystemLoader(self.templates)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "base_setup"
