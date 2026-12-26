from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_late():
    loader = FileSystemLoader(TEMPLATES)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "late"


TEMPLATES = Path(__file__).parent / "late"
