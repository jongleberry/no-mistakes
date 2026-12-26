from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def directory():
    return Path(__file__).parent / "helper_result"


def test_helper():
    loader = FileSystemLoader(directory())
    assert Environment(loader=loader).get_template("card.html").render().strip() == "helper_result"


ROOT = Path(__file__).parent / "initial"
LOADERS = (FileSystemLoader(ROOT) for _ in [0])
ROOT = Path(__file__).parent / "generator"


def test_lazy():
    loader = next(LOADERS)
    assert Environment(loader=loader).get_template("card.html").render().strip() == "generator"
