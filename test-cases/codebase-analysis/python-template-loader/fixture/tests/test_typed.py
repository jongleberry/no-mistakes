from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_typed():
    loader = FileSystemLoader(TEMPLATES)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"


TEMPLATES: Path = Path(__file__).parent / "typed"
