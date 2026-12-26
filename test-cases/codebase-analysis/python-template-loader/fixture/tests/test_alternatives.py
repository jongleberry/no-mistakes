import os
from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent


def test_attempt():
    try:
        int(os.getenv("MODE", "1"))
        templates = ROOT / "success"
    except ValueError:
        templates = ROOT / "exception"
    loader = FileSystemLoader(templates)
    assert Environment(loader=loader).get_template("card.html").render().strip() == templates.name


def test_match():
    match os.getenv("MODE"):
        case "1":
            templates = ROOT / "matched"
        case _:
            templates = ROOT / "default"
    loader = FileSystemLoader(templates)
    assert Environment(loader=loader).get_template("card.html").render().strip() == templates.name


def test_loop():
    templates = ROOT / "skipped"
    for _ in os.getenv("MODE", ""):
        templates = ROOT / "entered"
    loader = FileSystemLoader(templates)
    assert Environment(loader=loader).get_template("card.html").render().strip() == templates.name
