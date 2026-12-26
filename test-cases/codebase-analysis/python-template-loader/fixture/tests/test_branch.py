import os
from pathlib import Path
from jinja2 import Environment, FileSystemLoader

if os.getenv("SECOND"):
    TEMPLATES = Path(__file__).parent / "second"
else:
    TEMPLATES = Path(__file__).parent / "first"


def test_branch():
    loader = FileSystemLoader(TEMPLATES)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "card"
