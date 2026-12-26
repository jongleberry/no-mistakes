from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_resolved():
    root = (Path(__file__).parent / "nested" / "..").resolve().parent
    loader = FileSystemLoader(root / "pages")
    assert Environment(loader=loader).get_template("card.html").render().strip() == "root"
