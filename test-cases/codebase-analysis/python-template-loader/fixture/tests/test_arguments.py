import os
from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


def make_loader(searchpath):
    return FileSystemLoader(searchpath)


def test_arguments():
    first = make_loader(ROOT / "positional")
    last = make_loader(searchpath=ROOT / "keyword")
    assert Environment(loader=first).get_template("card.html").render().strip() == "positional"
    assert Environment(loader=last).get_template("card.html").render().strip() == "keyword"


def test_pairs():
    for name, searchpath in [("card.html", ROOT / "pair")]:
        loader = FileSystemLoader(searchpath)
        assert Environment(loader=loader).get_template(name).render().strip() == "pair"


class TestSetup:
    def setup_method(self):
        self.directory = ROOT / "before_return"
        if os.getenv("EARLY"):
            return
        self.directory = ROOT / "after_return"

    def test_directory(self):
        loader = FileSystemLoader(self.directory)
        assert Environment(loader=loader).get_template("card.html").render().strip() == self.directory.name


def test_conditional():
    searchpath = ROOT / "yes" if os.getenv("EARLY") else ROOT / "no"
    loader = FileSystemLoader(searchpath)
    assert Environment(loader=loader).get_template("card.html").render().strip() == searchpath.name


def build_loader(name, *directories):
    return Environment(loader=FileSystemLoader(directories)).get_template(name)


def test_variadic():
    template = build_loader("card.html", ROOT / "unused", ROOT / "variadic")
    assert template.render().strip() == "card"
