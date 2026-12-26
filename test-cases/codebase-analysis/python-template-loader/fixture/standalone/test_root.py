from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_root():
    loader = FileSystemLoader(Path(__file__).parent)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "root"
