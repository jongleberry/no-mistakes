from pathlib import Path
import jinja2.loaders as loaders
from jinja2 import Environment


class TestOther:
    searchpath = (Path(__file__) / ".." / "other").resolve()

    def test_other(self):
        loader = loaders.FileSystemLoader(searchpath=str(self.searchpath))
        assert Environment(loader=loader).get_template("card.html").render().strip() == "plum"
