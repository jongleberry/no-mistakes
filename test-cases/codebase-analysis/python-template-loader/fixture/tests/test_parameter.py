from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent / "parameter"


def test_default(searchpath=ROOT):
    loader = FileSystemLoader(searchpath)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "parameter"


ROOT = Path(__file__).parent / "other"
