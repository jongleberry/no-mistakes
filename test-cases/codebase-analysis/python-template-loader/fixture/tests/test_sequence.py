from pathlib import Path
from jinja2 import Environment, FileSystemLoader

ROOT = Path(__file__).parent
DIRECTORIES = (ROOT / "tuple",)


def test_sequence():
    paths = [ROOT / "sequence"]
    for loader, expected in [
        (FileSystemLoader(paths), "sequence"),
        (FileSystemLoader(DIRECTORIES), "tuple"),
    ]:
        assert Environment(loader=loader).get_template("card.html").render().strip() == expected
