from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def test_unpack():
    root = Path(__file__).parent
    templates, [other] = (root / "unpack", [root / "other"])
    assert other.is_dir()
    loader = FileSystemLoader(templates)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "unpack"
