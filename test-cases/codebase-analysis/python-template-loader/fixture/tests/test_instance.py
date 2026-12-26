from pathlib import Path
from jinja2 import Environment, FileSystemLoader


class TestInstance:
    def test_instance(self):
        self.searchpath = Path(__file__).parent / "instance"
        loader = FileSystemLoader(self.searchpath)
        assert Environment(loader=loader).get_template("card.html").render().strip() == "instance"
