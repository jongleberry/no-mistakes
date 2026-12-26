from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_reassigned():
    templates = Path(__file__).parent / "reassigned"
    templates = Environment(loader=FileSystemLoader(templates))
    assert templates.get_template("card.html").render().strip() == "reassigned"


def test_annotated():
    templates = Path(__file__).parent / "annotated"
    templates: Environment = Environment(loader=FileSystemLoader(templates))
    assert templates.get_template("card.html").render().strip() == "annotated"
