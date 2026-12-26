from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_card():
    loader = FileSystemLoader(Path(__file__).parent / "pages")
    template = Environment(loader=loader).get_template("card.html")
    assert template.render().strip() == "pear"
