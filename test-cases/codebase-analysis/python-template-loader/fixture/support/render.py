from pathlib import Path
from jinja2 import Environment, FileSystemLoader


def render():
    loader = FileSystemLoader(Path(__file__).parent / "rendered")
    return Environment(loader=loader).get_template("card.html").render().strip()
