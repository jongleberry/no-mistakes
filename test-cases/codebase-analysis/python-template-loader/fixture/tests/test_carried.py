from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_carried():
    root = Path(__file__).parent
    next_path = root / "intermediate"
    templates = root / "initial"
    for _ in range(3):
        loader = FileSystemLoader(templates)
        templates = next_path
        next_path = root / "carried"
    assert Environment(loader=loader).get_template("card.html").render().strip() == "carried"
