from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent / "eager"


def make_loader():
    return FileSystemLoader(ROOT)


LOADER = make_loader()
ROOT = Path(__file__).parent / "unused"


def test_eager():
    assert Environment(loader=LOADER).get_template("card.html").render().strip() == "eager"
